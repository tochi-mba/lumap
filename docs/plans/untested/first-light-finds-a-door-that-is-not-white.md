# first-light-finds-a-door-that-is-not-white

Written, not built or run. Tests only: no production code changed.

**One of the two tests is expected to fail.** It says what is wanted, and the finder probably
cannot do it today. The lead decides: cure the finder first (to-do
`the-finder-sees-a-door-as-bright-as-the-wall`), or hold this change back until then. As it
stands it would turn the gate red. It is not marked ignored.

## Files changed

- `crates/lumap-vision/tests/brown_door.rs`: new, two tests that call `find::from_camera`. It is
  in `tests/` and not in `src/find/` because a file there needs a `mod` line in `find/mod.rs`,
  which another crew holds.
- `todo/the-finder-sees-a-door-as-bright-as-the-wall.md`: new, the finder's fault.
- `todo/first-light-finds-a-door-that-is-not-white.md`: a dated note.

## Tests written

`cargo nextest run -p lumap-vision --test brown_door`

- `a_dark_brown_door_on_grainy_plaster_is_offered`: expected to pass.
- `a_brown_door_about_as_bright_as_its_grainy_plaster_is_offered`: expected to fail, at its second
  call (with grain). Its first call, the same door with no grain, is expected to pass; if that is
  the one that fails, the drawing or the test is wrong, not the finder.

The expectation comes from a throwaway Python copy of the finder's steps, not from lumap. Eight
drawings of the grain (the test uses the first):

| Door | Offered | Worst corner |
|---|---|---|
| dark brown [80, 48, 28] | 8 of 8 | 1.4 projector px (4 allowed) |
| brown [160, 90, 50] | 0 of 8 | |
| brown [160, 90, 50], no grain | yes | under 4 |

The claim in the to-do that the finder misses the brown door of the First light tests holds in the
same copy: on that fixture's own picture (160x90, a rough grain) it offers no door for brown, and
offers it within a pixel for a near-white one.

## To check by hand in the app

Nothing: no behaviour changed.

## To check on the real rig

Scan a room with a wooden door about as bright as its wall in the photo, and see whether the door
is offered.

## Least sure of

- The Python copy leaves out the circle search (a door cannot reach its limit, and circles only add
  offers) and the step from camera to projector, which is exactly times two here.
- The size of the grain is a choice, not a measurement of real plaster. The copy misses the brown
  door from a spread of 1.2 levels up to 5.8, the whole range tried, so the choice decides little.
- The exact brown decides more. Of five browns about as bright as the wall the copy missed three
  and found two, by whether a colour sits near the border of one of the finder's 18-level steps.
  The test uses the First light door's own colour, which is one of the missed.
- The door's `Tall panel, left` name is read from `describe`, not run.

## Left on the to-do

- Running both tests, and the lead's decision above.
- The to-do says the First light fixture's door was changed from brown to white. In commit
  `8f95c5cd` it is still brown ([160, 90, 50] in `first_light_tests.rs`), so that change is not
  here yet. By the copy, `a_thing_on_the_wall_can_be_picked_in_place_of_all_of_it` would press a
  stray patch of grain, not the door. Not touched: the file is held.

## Changelog line

None needed: tests only.
