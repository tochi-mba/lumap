# Endless canvas: the drawing and the hands, written and not proved

Session level only. Nothing in the app starts it: no tile, no cue, no saving. The changelog and the
guide say nothing about it for that reason.

## Files changed

- `crates/lumap-session/src/room/hand_pen.rs`: the pen draws on any `Paper` (a small trait: pen,
  mark, take_back); hand paint's `Canvas` is one, the endless drawing the other. The two new
  modules are declared here, because `room.rs` is at 998 lines.
- `crates/lumap-session/src/room/hand_pen/endless.rs`: the drawing. Places are pairs of `i128`, in
  2^-112 of the first wall; each stroke has one and its points are measured from it. View, hold,
  eased zoom (two doublings a second at most), ends (8 doublings out, 90 in), the box the view stays
  in, the way home, and the picture.
- `crates/lumap-session/src/room/hand_pen/endless_hands.rs`: a pinch draws (the hand pen as it is),
  one open hand drags, two open hands zoom about the point between them, after 0.3 s.
- Tests beside them: `endless_tests.rs`, `endless_hands_tests.rs`.

`crates/lumap-vision/src/gestures.rs` was not changed. The camera's report has signs for the first
hand only, but `GestureClassifier` reads any hand, so each hand gets one of its own.

Choices that differ from the to-do:

- In session, not `lumap-core`, as the lead asked. `endless.rs` uses no camera, so it can move.
- No tree of tiles: one exact place a stroke does the same with less. The end is 2^98 from one to
  the other, not truly without end.
- The way home goes dark for a second and comes back at the first stroke. Zooming from deep down in
  2 s would break the limit of one doubling in half a second.
- Zooming takes two open hands. A pinch always draws.

## Tests written

`WGPU_BACKEND=vulkan cargo nextest run -p lumap-session --all-features -E 'test(/room::hand_pen/)'`

This also runs the hand pen's own four tests, which must pass unchanged.

`room::hand_pen::endless::tests`:

- `lines_drawn_forty_doublings_apart_stay_where_they_were_drawn`
- `a_zoom_keeps_what_is_between_the_hands_and_grows_the_rest_round_it`
- `the_wall_never_doubles_in_less_than_half_a_second`
- `the_drawing_cannot_be_pushed_away_or_zoomed_past_its_ends`
- `a_pull_far_off_the_wall_stops_at_the_edge_it_was_made_to` (second reader's)
- `the_way_home_goes_through_the_dark_to_the_first_stroke`
- `a_drawing_seen_from_far_out_is_a_small_mark`
- `more_strokes_than_one_canvas_holds_are_all_on_the_wall`
- `a_line_zoomed_into_has_no_gaps`
- `a_line_taken_back_is_gone_and_the_ones_before_it_stay`
- `a_new_colour_carries_the_line_on_and_leaves_what_is_drawn`

`room::hand_pen::endless_hands::tests`:

- `two_open_hands_moved_apart_zoom_about_the_point_between_them`
- `hands_seen_for_less_than_the_time_that_means_it_do_nothing`
- `one_open_hand_drags_the_drawing`
- `a_line_under_way_is_not_moved_by_another_open_hand`
- `a_camera_that_loses_a_hand_for_a_moment_moves_nothing`

Then, once without the tests, for the `allow(dead_code)` of the two modules:

`cargo clippy -p lumap-session --all-features -- -D warnings`

`cargo clippy -p lumap-session --all-features --all-targets -- -D warnings`

## To check by hand in the app

- The new drawing cannot be reached.
- Hand paint, whose pen was touched: a pinch draws, a very short one is taken back.

## To check on the real rig

- Nothing until a tile starts it. Then: whether 0.12 s of easing hides the tremble of a hand,
  whether about half a second before a zoom starts (0.18 s for the sign, then 0.3 s) feels slow, and
  whether the dark on the way home reads as going home.

## Least sure of

- `&mut impl Paper` taking the `&mut Canvas` of `render_paint` in `room.rs` and giving it back for
  the lines after it.
- Clippy's pedantic lints on `render` in `endless.rs` (length) and on the tuples in
  `endless_hands.rs`.
- The tests' thresholds on light (over 100 of 255) are worked out from `neon` and `disc` in
  `lumap_vision::paint`, not seen in a picture. Nobody has looked at one.
- Speed is not measured. Each batch of 480 strokes costs a whole canvas and a merge over every
  pixel, each frame, with nothing kept between frames: the 8 ms at 1920x1080 is not likely to hold
  with many strokes in view. Strokes under 2 pixels are cheap: one pixel each.
- Where two batches cross, the brighter pixel wins as a whole, so a crossing may show a thin edge.

## Left on the to-do

- Waits for `wall-apps-a-third-kind`: the tile, its card and controls, the wall's hint, the picture
  that keeps the drawing hand lit (`EndlessHands::read` gives where it is), OSC addresses, being a
  cue's content, and not drawing while blacked out.
- Waits for `hands-no-false-signs-in-a-full-room`: telling one person's two hands from two people's,
  and how often a false open hand drags the drawing.
- Waits for nobody: saving with the show, undo and *Clear everything*, the frame time with 50,000
  strokes, the arrow to the nearest stroke, mouse and wheel, the phone page, glow with the music,
  the guide, and "play the dive".

## Second reading

By reading only; nothing was compiled or run. `rustfmt --check` and `todo.py check` pass.

Checked: every name, path, type and visibility the new files use, against `lumap_vision` (paint,
gestures, hand_track, pointer, fake_hand), `lumap_core` (geom, cammap) and `room.rs`; borrows;
clippy's pedantic list with the workspace's exceptions; the light and place each test expects,
worked out by hand from `neon`, `disc` and the easing.

- Hand paint is as it was. `Paper for Canvas` calls the canvas's own methods (they win over the
  trait's, so nothing calls itself), the only caller is `render_paint` in `room.rs`, and its
  `&mut Canvas` is lent, not given away, so the lines after it still have it. Its tests are untouched.
- `mod endless;` in `room/hand_pen.rs` is `room/hand_pen/endless.rs`; the `#[path]` of the tests is
  from the file's own folder. Both right.
- Speed: at most `2 * dt` doublings a step, `dt` at most 0.1 s. True, also after a stall. Only the
  zoom is limited: a drag is eased and has no limit.
- "Cannot be pushed out of reach" is true of the box only: deep in, a person can still drag to where
  nothing is in view. The way home is what brings them back, and nothing calls it yet.
- Numbers: with hands on the wall nothing goes past 2^125 of the 2^127 there are.

Fixed:

- `endless.rs`, `moved` and `walls`: a pixel far off the wall (a mouse dragged out of the window,
  later) went past `i128`: a panic in a debug build, the opposite edge in a release one. They stop at
  the end now. `the_drawing_cannot_be_pushed_away_or_zoomed_past_its_ends` missed it, because what it
  holds is at exactly 0; the new test holds something left of the middle.
- `hand_pen.rs`, the two `mod` lines: `allow` with a reason in place of `expect`, as
  `lumap-sources/src/generator/helpers.rs` has for code that waits. Either should pass; `allow`
  cannot fail when a part of it comes into use.

Each test without the change: none of them compiles without the new modules. What each would catch:

- forty doublings: places kept as one `f64`. Zoom about a point: a wrong middle.
- never doubles faster: no limit, no longest step, or a zoom that ends with the hands.
- ends and push: no clamp. Far pull: plain `+` (panics). Way home: no dark, or drawing on the way.
- small mark: no speck. More strokes: one canvas (it drops the oldest over 512). No gaps: a line fed
  in pieces over a quarter of the diagonal. Taken back, new colour: the obvious.
- two hands, one hand: no zoom, no drag. Less than the time: `MEANT` at 0 fails it with 9 pictures.
- line under way: a drag that goes on while the pen draws. Lost hand: a grip dropped for a carried
  hand, which then takes hold anew at 200 pixels and zooms nothing.

Not decided by reading: the frame time (one 50,000-stroke picture has not been timed), how it looks,
and how it feels in a hand.

Verdict: ready for the lane.
