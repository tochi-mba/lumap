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

## Second reading

Read 2026-12-22 by an agent that did not write it. Read only: nothing was compiled or run but
rustfmt (clean) and `todo.py check` (well formed). No code was changed.

**Can the photo be written without a yes in that same export?** Every caller was followed:

- The dialog is the only place that sets `Actions::export_game_kit`. With the photo ticked, the
  export button only opens the question. The answer is put into the one `KitPacks` that is
  exported. A second export, or one after a cancelled folder choice or an error, asks again.
  Opening the dialog starts from `KitPacks::ALL`, where the photo is off, and forgets a question
  left open.
- `lumap export-stage --complete` uses `ALL` through `write_game_kit`, which has no scans.
- The lab's `export` calls `export_stage_kit`, and auto-sync writes `stage.json` only.
- No phone route, assistant tool or MCP tool exports the kit. No choice is kept in the show or the
  settings.
- One gap: the lab can press any labelled button, so it can press *Put it in*. The folder window
  after it is the system's own, which the lab cannot answer, so a person is still there, but that
  person may not have seen the question. `lab/guard.rs` keeps a phone's question from the lab;
  this question could have the same guard.

**Files in the person's folder.** Nothing is deleted. `depth.png` and `room.jpg` are written over
without a word when the folder already has files of those names, as `README.md` and `stage.json`
were before this change. `room.jpg` is a likely name for a person's own photo. The names come from
the to-do, so they were left.

**Left it out, and still there.** After an export with the photo, a second one to the same folder
with *Leave it out* keeps the old `room.jpg`, and only the guide says so. The status line should
say that an earlier photo is still in the folder.

**As a compiler.** Names, signatures, visibility, struct literals and casts agree with the source.
`image` 0.25 is built with `png` and `jpeg`, and `Luma<u16>` can be saved, so `depth.png` needs no
new feature. The numbers in the tests were worked by hand: grey 46421 for the box, and the wall's
left edge at 4 hundredths, past the red strip of 3.

**For the lane to watch**, most likely first:

1. The UI test: the focus on *Leave it out*, and the hand-made scan staying in the store once
   `outputs[0].scan` names a folder that has no files.
2. Type inference on `ImageBuffer::from_raw(..).context(..)` in `depth_picture`.
3. `docs/ordinary-names.txt` and the site's pages, as the writer says.

Verdict: ready for the lane, with doubts (writes over a person's own `room.jpg` or `depth.png`; an earlier photo stays after "Leave it out" without a word on screen; the lab can press "Put it in")

## Rework after the second reading

Written 2026-12-22. Not built, not run. Two of the three doubts are answered:

- **An earlier photo.** `Editor::export_game_kit` (`state/game_dev.rs`): when the photo is not in this
  export and the folder has a `room.jpg`, the status line ends with "An earlier room.jpg is still in
  that folder: if it shows your room, delete it before you give the kit to anyone". The file is not
  touched. lumap cannot tell its own `room.jpg` from a person's, so the words say "if".
- **The lab.** *Put it in* goes through `refuse_all_but_a_person`, the check the show's own questions
  use (`panels/steps/game_kit.rs`): the lab is refused and told so, and so is a phone that has the
  pointer. *Leave it out* stays the lab's to press.

Not changed: an export with the photo still writes over a file called `room.jpg`, and one with the
depth picture over `depth.png`. That is for the lead to decide.

Tests:

- `a_picture_of_the_room_goes_into_the_kit_only_when_asked_and_the_status_says_so` (longer)
  - `cargo nextest run -p lumap-session a_picture_of_the_room_goes_into_the_kit`
- `the_lab_cannot_put_the_photo_of_the_room_in_a_kit`
  - `cargo nextest run -p lumap-app the_lab_cannot_put_the_photo`

To check by hand: the longer status line can be read whole on a small laptop screen.

Least sure of: the lab test sets a person's last press to a minute ago so that the lab is not held up,
and expects the lab to reach a button inside the dialog.

## Second reading of the rework

Read 2026-12-22 by an agent that did not write it. Nothing was compiled or run but rustfmt (clean) and
`todo.py check`.

- **The earlier photo.** The line is right: it shows only when this export left the photo out and a
  `room.jpg` is a file in that folder, and nothing touches the file. It is said for a person's own
  `room.jpg` too, which is why it says "if".
- **"Put it in".** `refuse_all_but_a_person` refuses the lab and a phone that has the pointer, by click
  and by key. The question stays open after a refusal, and nothing is written. The lab may still tick
  the box and press *Leave it out*.
- **The tests, by hand.** The longer one exports with the photo, then without: the file's bytes stay and
  the status has the sentence. The lab test gets 403, the question still stands and there is no
  `stage.json`; then a person's click writes `room.jpg`. Both fail without the rework.

**Writing over `room.jpg` and `depth.png`: acceptable.** The person chooses the folder for the kit, the
names are the kit's own, and `README.md` and `stage.json` are written over in the same way already.
Exporting again to the same folder has to replace the old pictures. The cost is real all the same:
somebody's own `room.jpg` would be gone for good, and nothing on the screen says so beforehand. The
guide now says it. A question after the folder is chosen would be a change of its own.

**Names.** Exactly these three of this change are reported by the names check and have to go into
`docs/ordinary-names.txt` (held): `A depth picture of the room`, `The photo of the room` and
`Put it in`. The question ends with a question mark, so it is not read as a name, and `Leave it out`
is there already.

**For the lane to watch:** the lab test needs the hand-made scan to stay in the store, as the test of
the first commit does.

Verdict: ready for the lane, with doubts (an export with a picture replaces a file of the same name without asking; only the guide says so)
