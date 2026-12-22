# Is somebody in the light: the judging

Written, not built or run. It is the pure part: nothing calls it, so the light on the wall is the
same as before. LIGHT AND PEOPLE: read by a second agent, built and tested before it lands.

## Files changed

- `crates/lumap-vision/src/in_the_light.rs` (new): `judge`, `Seen`, `Why`, `EmptyRoom`,
  `somebody_may_be_there`.
- `crates/lumap-vision/src/in_the_light_tests.rs` (new).
- `crates/lumap-vision/src/lib.rs`: declares the module.
- `todo/`: the audit as a note on `somebody-is-in-the-light`, and thirteen tasks split off it.

## Tests written

All in `in_the_light::tests`, run by `cargo nextest run -p lumap-vision in_the_light`:

- `a_lit_empty_room_is_empty_and_what_the_camera_misses_is_not`
- `a_body_or_a_shadow_unlike_the_wall_is_somebody`
- `a_shadow_too_faint_to_see_is_never_called_nobody`: also that whatever `shadow::outside` finds
  is somebody here, and that under 8 % light it finds nothing.
- `a_room_a_little_brighter_than_its_scan_hides_no_shadow`
- `a_picture_that_changes_too_much_to_tell_is_not_an_empty_one`
- `pictures_that_do_not_belong_together_and_no_places_are_not_an_empty_room`

The drawn room and the same whole-number rules were copied into a throwaway Python script, and
every bound in the tests holds there. That is not a run of this code.

## To check by hand in the app

Nothing: the app does not reach it yet.

## To check on the real rig

Nothing until `beam-says-when-it-cannot-tell` wires it; then `beam-dimming-on-the-real-rig`.

## Least sure of

- A body as bright as the lit wall that hides its own shadow (a white shirt, a camera beside the
  projector) is still called nobody, as today. In the drawn room, from the side, about half of
  such a person's places are. `shadow-body-or-only-dark` is the cure.
- "Two margins of change is too much to tell" is a choice. The two margins of light a place needs
  follow from the margin itself; the noise of a real camera comes on top and was drawn at 3 levels.
- A map that fills in places the camera never read gives them a pixel, and they are judged by it.
- Clippy pedantic was judged by eye.

## Left on the to-do

The parts in the `depends` of `todo/somebody-is-in-the-light.md`, and four that stand on their own.
Wiring needs no file another crew holds: `SideView::blocked` in `crates/lumap-session/src/beam.rs`.
It waits because a place held dark cannot clear itself, so the level it is held at, and how it
rises, come first (`beam-over-the-window-dims-by-share`, `beam-light-comes-back-softly`).

## Changelog line

None: a person cannot notice it yet.

## Second reading

By an agent that did not write it. Read against the source; nothing built. The drawn room, the rule
and the first five tests were written again in Python from the Rust: every bound holds.

- **Every way to `Nobody`.** It needs the pictures to fit, a camera pixel, less than a margin off
  either way, two margins of light over black and less than two margins of change. The comparisons
  are the safe way round at their edges. A `dimmest` over `brightest` errs to somebody. There are
  no floats in `judge`, so no NaN. A margin of 0 answers somebody everywhere.
- **Fixed:** the two margins stopped at 255, so with a margin of 128 or more a shadow could be
  called nobody. Nothing sets such a margin today. Now counted in 16 bits.
- **Fixed (words):** the module named one case it misses. There are more, and they are listed there
  now: a body brighter than a wall that is itself near 255; light the rest of the picture throws
  into a shadow by way of the room; a soft shadow near the lens; whoever came since the picture;
  one camera pixel for a whole place. With the usual margin the band that passes for a steady wall
  is 35 levels wide, up to 69 where the show changes a little. None of these is new: today's
  dimming misses them too.
- **Tests:** they draw people and shadows. With each rule taken out in the script (view, small, too
  dark, one margin for two, changing) at least one test fails. None draws a clipped wall or light
  thrown back by the room.
- **Claims checked at the lines named:** outputs_paint.rs `beam_boxes` paints 128 and up solid black
  and nothing below: true. beams.rs:38 only a Second view: true. beams.rs:149 black when nothing is
  judged: true. beam.rs:39,41,51 and 162-172 (the waits, three places, unseen places lit): true.
  scene.rs `finish` only multiplies: true.
- **The to-dos:** `todo.py check` passes, no circle in `depends`, no duplicate found (the nearest,
  `party-keeps-light-off-people-and-your-volume` and `shadow-body-or-only-dark`, are other work).
  **One had a fault, now written on it:** `beam-says-when-it-cannot-tell` as described would make an
  empty wall go up and down between 30 % and full for ever, because its own rise counts as
  `Changing`. Solve that before wiring.
- **Nothing calls it:** one `pub mod` line in `lib.rs`, no other use in any `.rs` file.

To watch when it compiles: clippy pedantic only; no type or borrow fault was found by eye.

LIGHT AND PEOPLE: built and tested before it lands.

Verdict: ready for the lane, with doubts (sound to build on as a filter that says less than today
"nobody is there"; it is not proof that a place is empty, and its first caller must solve the
rise that undoes itself).
