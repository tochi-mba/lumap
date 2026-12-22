# A renamed display keeps what the camera saw

Written, not built or run. Nothing that is saved changes: not the show file, and `sightings.json`
is written exactly as before.

## Files changed

- `crates/lumap-session/src/sighting.rs`: `kept_sighting` compares where the picture went without the
  display's name (new private `but_its_name`).
- `crates/lumap-session/src/sighting_tests.rs`: two tests and a helper.
- `docs/rig/camera-check.md`: "How long an answer counts".

`crates/lumap-core/src/project/output.rs`, which the to-do names, needed no change.

## Tests written

`cargo nextest run -p lumap-session sighting`

- `a_display_that_only_changed_its_name_keeps_what_the_camera_saw`: a real check on fake cameras,
  the file read again, the display renamed by `settle_displays`, and the answer still counts. Another
  place, no display, and another size each drop it.
- `answers_kept_by_an_older_lumap_still_count_under_the_displays_new_name`: a literal
  `sightings.json` as lumap 0.16 writes it.

Both fail without the change at the first look under the new name.

## To check by hand in the app

Nothing beyond the rig check below.

## To check on the real rig

Check a camera, close lumap, make Windows number the displays afresh (restart, or another cable) and
open the show: once the camera has seen the same picture for two seconds, its card says what it said
before. If the card says *not checked*, look whether the display's place on the desktop changed too.

## Least sure of

- That Windows leaves the display at the same place on the desktop when it renumbers. If it moves it
  as well, the answer is still dropped, as before.
- Another projector of the same size at the same place on the desktop now counts as the same one
  whatever its name. Before, it did so only when it also had the old name.

## Left on the to-do

Nothing of what it asks. Not asked for: an answer that follows a display to another place, by the
monitor's own mark (`DisplayMark::identity`). That would add a field to `sightings.json`.

## Changelog line

A camera's answer to "does it see the wall" now survives Windows giving the projector's display
another number after a restart, so the check need not run again.

## Second reading

Read against the source, nothing built. The new function alone was copied into a throwaway program
and run with plain `rustc`: it holds for the renamed, moved, resized, unnamed and unplaced cases.

**What a kept answer gates.** Every reader of `sees`, `sees_wall`, `kept_sighting` and what is made
of them was followed:

- whether the check runs by itself before a scan (`scan_waits`): the camera must have seen *all* of
  every projector asked for. A wrongly kept answer skips the check, and the scan then reads the wall
  itself or fails;
- which camera is chosen for the show when nobody chose one (`widest_camera`);
- how far behind the camera is (`seen_delay`): the scan's waits, the first guess of the delay for
  hands, shadows and motion, and Borrow a Colour;
- "does not see the wall" while recording and filming, and the words and pills on the cards;
- `eyes::trust`, which says whether a camera may place things on the wall, *beam masks* included in
  its words. Nothing outside its own file and tests calls it today.

**Light on people: not gated.** Beam dimming (`beam.rs`, `editor/beams.rs`) goes by the scan and the
delay the scan measured, and never asks for a sighting. **The editor's window and the projector's:
not gated.** They go by `placed_on` and `settle_displays`, which read no sighting. So this is not one
of the never-written-first kinds.

**What is looser.** Another monitor of the same size at the same place now keeps the answer.
`settle_displays` can tell when that happens (`How::NewDisplay`: it takes the monitor for the
projector's and asks a person), and the answer counts all the same. Before, the change of name
dropped it. For what is gated today, same size and same place, with the camera's view unchanged, is
enough: the worst is a scan without its check. It is not enough for light on people. Whoever wires
`eyes::trust` to a beam mask must first make the answer hold on to the monitor
(`DisplayMark::identity`, an optional field in `sightings.json`).

**The code.** `but_its_name` leaves out the name and nothing else. A field added to `Placement` is
compared by default. Text it does not know is compared whole. A name with quotes in it is handled.

**The tests.** The first goes through the real `settle_displays`: no marks, so `by_name` takes
`DISPLAY3` by place and size and `settle_on` renames the placement. The literal's `shown_on` is
exactly what the base writes, and the fields it leaves out are optional ones. Both fail without the
change. The page's sentence is true to the code. Formatting and the to-do list check are clean.

**Fixed.** Nothing needed it.

**For the lane.** Nothing is expected to fail to compile. The first test runs a whole check on fake
cameras, so it takes as long as `every_camera_is_asked_at_once_and_the_answers_are_kept`.

Verdict: ready for the lane, with doubts (a different projector of the same size at the same place keeps the answer; harmless for what is gated today, not once `eyes::trust` is wired to light)
