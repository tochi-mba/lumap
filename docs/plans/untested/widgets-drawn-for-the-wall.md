# Widgets drawn for the wall, part 1: the shape of the surface, and the kept still layer

Written 2026-12-22 by reading. Not built, not run, no picture looked at.

The to-do was more than one change can carry. This is the first part; the later ones are to-dos of
their own: `widgets-sharp-at-the-projectors-size`, `widgets-skip-letters-the-font-lacks`,
`widgets-keep-their-colour-when-bright`, `widgets-words-read-from-the-bed`,
`widgets-move-gently-and-never-burn-in`, and `countdown-starts-at-the-next-new-year`. Shape comes
first because every later part draws into it. The colour limiter comes before the brighter words
because brighter words need it.

**Read this first:** the to-do carries a note (D13) that work for it exists on an unpushed branch on
the owner's PC and should be pushed before anyone starts again. That branch cannot be seen from
here. This change was written without it, so the two must be compared before either is merged.

## Files changed

All in `crates/lumap-sources/src/widget/`:

- `still.rs` (new): the kept layer (one canvas for each widget source), its key, and which kinds
  move. The key holds every setting and everything a still part reads (size, room light, place,
  time zone, the day or minute, a file's text, the track's name) and is compared whole.
- `mod.rs`: `shaped_size`; `draw_over`, the one way a widget is drawn, which the public
  `render_widget_frame_live` uses too; margins and title sized by the shorter side; the drawing
  split into `draw_still` and `draw_moving`.
- `source.rs`: the widget takes its shape through `set_shown_aspect`, keeps its layer, and gives
  back the same picture when nothing changed. `still_drawn` counts the layers drawn.
- `draw.rs`: on a body taller than wide the graphic goes across and the words below it; the
  Countdown's three numbers stand one above the other; a block of words shrinks before it cuts a
  word in two. Timer and Countdown split. The moon is worked out for the start of the minute.
- `words.rs`, `media.rs`, `productivity.rs`, `telemetry.rs`, `wellness.rs`: the same split, and on a
  tall shape: to-do items wrap, the weather's sky goes below the temperature, the VU meters stand
  one above the other, the habit dots go right across, the tiles are two by three.
- `layout.rs`: `whole_words_size`; in tests only, a list of what was cut short.
- `shape_tests.rs` (new).

Also the to-do itself and six new ones.

## Tests written

`cargo nextest run -p lumap-sources widget::shape_tests` runs:

- `a_show_draws_every_widget_at_the_shape_of_its_surface_and_inside_it` (through `SourceSet::open`
  and `poll_at`: every kind and mode on a door, a square and a 4:1 shelf)
- `a_graphic_on_a_door_is_as_wide_as_the_door_lets_it_be`
- `no_widget_cuts_its_own_words_short_at_any_shape`
- `a_widget_nothing_shows_keeps_its_panel_and_a_wide_one_its_finer_picture`
- `a_moving_widget_draws_its_still_part_once` (the count, over 31 frames that differ, and that it
  goes up when the title, the shape or the light changes)
- `a_picture_over_a_kept_layer_is_the_one_drawn_whole` (a key that forgets something fails here)
- `a_widget_with_nothing_new_to_show_gives_the_same_picture`
- `a_list_read_from_a_file_replaces_the_layer_drawn_before_it_came`

`cargo nextest run -p lumap-sources widget::layout` runs `type_shrinks_until_no_word_is_cut_in_two`.

The existing widget tests must stay green: `cargo nextest run -p lumap-sources widget`, then the
whole crate.

## To check by hand in the app

- Put each widget on a door, a square and a long shelf: rings round, words whole, nothing at the edge.
- Open an old show with a widget, with and without *Wide widget layout*.
- Drag a corner of a surface that shows a widget: it is only drawn at the new shape once the line
  under "Left on the to-do" is in.
- Leave Moon & sun and Day agenda up over a minute, and Quote of the day over midnight: they change.
- Play music with the Audio scope in all four modes, and change track: the title changes.

## To check on the real rig

- Each kind on the real door from the bed: is it read, and does it fill the door?
- The Vinyl platter on the door with fast music. Its label's beat light is as it was, but the
  label is about three times as wide there, so more of the wall swells with each beat.

## Least sure of

- The label of the Vinyl platter and the hub of the radial spectrum brighten with `beat_hit`, as
  before. I did not work out whether a song over 180 beats a minute passes three rises a second;
  a larger label makes the answer matter more.
- Time was not measured. Laying the kept layer down costs one pass over the picture for each redraw
  of a moving widget. A kept layer takes about 1.5 MB (2.5 MB for a wide one).
- The Status tiles on a tall surface are two by three even when *3 x 2 tiles* is chosen.
- A widget on a very tall surface (4:1) stands in the middle of it and does not fill its height.
- The order light is added in has changed for a few kinds, so a pixel may differ by one step from
  the old picture. I found no golden image that holds a widget.
- `a_moving_widget_draws_its_still_part_once` uses the computer's clock, because `with_feeds` takes
  no other. If the time zone arrives after the wait gave up, the count is one higher.
- `ptr_eq` in `a_widget_with_nothing_new_to_show_gives_the_same_picture` can fail under plain
  `cargo test` if another test's file arrives in the same process, as in the HUD test beside it.
- For a compiler or clippy to judge: the bind-by-move guard in `StillLayer::get`, and `#[cfg(test)]`
  on a statement in `layout.rs`.
- Most of the to-do's exact numbers are in an audit file that is not in the repository.

## Left on the to-do

- `crates/lumap-sources/src/source_set.rs`, line 281, in `sync_one` (another crew's file):

      SourceKind::Generator { .. } | SourceKind::TestPattern { .. } | SourceKind::Widget(_)

  Until it is in, a widget is told its shape when it is opened but not when its surface is moved
  or when it is put on another surface. A test for it belongs beside
  `a_show_draws_its_grid_and_its_generators_at_the_shape_of_their_surfaces` in `shape.rs`.
- The hint of *Wide widget layout* (`ambient_widget_inspector.rs:88`) and `docs/design/widgets.md`:
  on a surface the switch now gives a finer picture, no longer a shape.
- `CHANGELOG.md`, under Changed: "A widget is drawn at the shape of its surface: on a door its
  picture is above its words, and circles are round."
