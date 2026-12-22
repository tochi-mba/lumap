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

## Second reading

2026-12-22, by an agent that did not write it. Read only: nothing was built or run.

Checked and found right:
- Names, types, borrows and visibility. `Drag` is built in one place (`Drag::new`), so the new field is
  always set. `snap_body` has one caller, and all its tests pass the new argument. `snap_with_guides` is
  still used (corners). `rustfmt --edition 2021` (the workspace's) is clean.
- Without a line it lay on, `snap_body` gives what it gave: the nearest line over all points, each axis alone.
- *Edit on the wall* shares this code. No drawing code changed; `draw_drag` still draws only `snap_guides`
  while something is dragged, and there are now fewer of them.
- One undo step: `let_go` is untouched, and several surfaces still move by `delta - together`.
- The numbers of the unit test and of both pointer tests, by hand. The first pointer test and the leaning
  one fail without the change; the other pointer test only guards, as its writer says.
- `a_whole_surface_catches_on_the_nearest_line`: its second half pinned that a surface lying on a line is
  held from the first moment. The to-do asks for the opposite: "The line the drag started on does not pull
  until the surface has left it once." No guarantee is lost: the held case is still pinned (`[true; 2]`),
  and the new tests pin the other.
- Half a point is on the screen, not in the picture: zoomed in it is a smaller part of the picture, zoomed
  out up to a pixel or two of the projector. A surface that was snapped lies on its line exactly, so it is
  found at every zoom.
- A curved surface across a line: all control points count, bend handles too. If one lay on the line, that
  line stays quiet until every point is out of its reach, so a fine net has to go right across. Before, its
  middle row caught on the centre at once; now not in a drag that began there. It follows the hand meanwhile.

Fixed: the what's-new line stood in the 0.16 list; it is now under `## New in 0.16.1` (owner decision D5).
The changelog line went from Added to Fixed.

Doubts, none against the to-do's words, all in `handles/drag.rs`:
- `LIES_ON` (line 23): put a surface 2 points off a line and let go. The next drag starts off the line but
  in its reach, so it is pulled back on at once, and leaves only after 8 points. Two small moves in a row
  therefore still stick. Try this by hand; if it annoys, a line in reach at the start should wait too.
- `let_lines_go` (line 284): a surface on the middle line dragged sideways used to be held level. Now a
  hand that drifts 3 points down takes it off the line with nothing said. That follows from the to-do;
  try it by hand.
- One jump of the pointer, in a single frame, from a line to one the far side lay on does not catch.

Not of the never-written-first kind.

Verdict: ready to build.
