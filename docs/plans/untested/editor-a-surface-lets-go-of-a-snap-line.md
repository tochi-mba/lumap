# A surface lets go of a snap line (editor-a-surface-lets-go-of-a-snap-line)

Written 2026-12-22 by reading. Not built, not run, no test run. Site docs not regenerated.

## Files changed

- `crates/lumap-app/src/editor/handles/drag.rs`: `snap_body` leaves out the lines the surface lay on
  (within half a screen point) when the drag began, until no point of it is within reach of them;
  `Drag` remembers that, across and down apart. Every other line pulls as before.
- `crates/lumap-app/src/editor/handles/sides.rs`: `size` and `nearer` can be used by `drag.rs`.
- `crates/lumap-app/src/editor/handles_tests.rs`, `ui_tests/handle_drag_tests.rs`: tests.
- `docs/design/corner-pin.md`, `docs/reference/whats-new/0-16.md`, `CHANGELOG.md`.

## Tests written

- `cargo nextest run -p lumap-app --all-features -E 'test(/a_surface_that_lies_on_a_line_moves_off_it/)'`:
  the real pointer; fails without the change.
- `cargo nextest run -p lumap-app --all-features -E 'test(/another_surface_dragged_up_to_the_line/)'`:
  guards what must stay; passes without the change too.
- `cargo nextest run -p lumap-app --all-features -E 'test(/only_the_line_a_surface_lay_on_lets_go/)'`:
  a leaning side, another surface's line, and coming back.
- Changed: `a_whole_surface_catches_on_the_nearest_line` passes the new argument. Its second half said that
  lying on a line shows the line from the first moment, which is the fault; it now says so of a surface that
  has been away and come back.
- Also touched by this: `-E 'test(/handles::tests|handle_drag_tests|canvas_tests/)'`

## To check by hand in the app

- *Snap* on, a surface on the middle line: drag it two pixels down. It follows, and no line shows.
- In the same drag go well away and come back: it catches and the line shows.
- A surface as large as the picture, and several chosen together: the same.

## To check on the real rig

- *Edit on the wall*: the same drag on the projector's window. Nothing new is drawn there.

## Least sure of

- That it compiles.
- That a press counts as a drag after 6 points of movement (egui's default), which the first test needs.
- Half a point as "lies on it": a surface one point off a line is still pulled onto it, as today.
- On a finely curved surface a line that still crosses it counts as not left, so it does not catch there again
  until the whole surface is clear.

## Left on the to-do

- Nothing of what it asks. A corner or a side that lies on a line still sticks as before: the to-do speaks
  only of surfaces.
