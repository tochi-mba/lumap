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

- **First: compare this with the unpushed branch on the owner's PC (D13) before either lands.** Both
  do the same to-do, and only one of them should go in.
- Put each widget on a door, a square and a long shelf: rings round, words whole, nothing at the edge.
- Open an old show with a widget, with and without *Wide widget layout*.
- Drag a corner of a surface that shows a widget. Until the line under "Left on the to-do" is in,
  the widget keeps the shape its surface had when the widget was opened: it is squeezed or stretched
  to the new corners, as every widget is today. The same goes for a widget put on another surface.
  Opening the show again draws it at the right shape.
- Leave Moon & sun and Day agenda up over a minute, and Quote of the day over midnight: they change.
- Play music with the Audio scope in all four modes, and change track: the title changes.

## To check on the real rig

- Each kind on the real door from the bed: is it read, and does it fill the door?
- The Vinyl platter on the door with fast music. Its label now rises only a little on each beat
  (see "Second reading"): does it still read as moving with the song?

## Least sure of

- Time was not measured. Laying the kept layer down costs one pass over the picture for each redraw
  of a moving widget. A kept layer takes about 1.5 MB (2.5 MB for a wide one).
- The Status tiles on a tall surface are two by three even when *3 x 2 tiles* is chosen, and nothing
  says so (`status-tiles-say-when-the-shape-chooses-their-rows`).
- A widget on a very tall surface (4:1) stands in the middle of it and does not fill its height.
- The order light is added in has changed for a few kinds, so a pixel may differ by one step from
  the old picture. I found no golden image that holds a widget.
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

## Second reading

Read 2026-12-22 by someone who did not write it. Not built, not run. Numbers marked *model* come from
small throwaway Python copies of the layout and of two drawings, not from this code.

Changed in this reading:

- `media.rs`: the record's label rose by 0.35 on a beat, about a third of full light with a white
  accent (*model*). The app's own pulse answers at most three beats a second (`BEAT_GAP_LEAST` in
  `lumap-session/src/pulse.rs`), except that a live beat it takes for 180 a minute or slower is passed
  on as it comes. The widget had no limit of its own: given every beat, its label rose 3 times a
  second at 180, 4 at 195 and 4 at 210 (*model*). `LABEL_LIFT` is now 0.08, a rise of about 0.09, so
  no beat can make a flash. The label is dimmer on the beat than before and the same between beats.
  Test: `a_beat_lifts_the_records_label_by_too_little_to_flash`.
- `source.rs`: a file that arrives for another widget no longer throws the picture away. The widget
  looks again, and gives back the same picture if its own layer is unchanged. That was also what
  could fail `a_widget_with_nothing_new_to_show_gives_the_same_picture` by chance.
- `source.rs` (tests only) `on_clock`, and `shape_tests.rs`: all tests there but one now have a clock,
  player and readings of their own. The one left goes through `SourceSet`, which has no other clock.
- `layout.rs` (tests only): a word cut in two is noted as well as words cut short, so
  `no_widget_cuts_its_own_words_short_at_any_shape` sees both. A pillar (1:4) joins the shapes.

The still layer's key, kind by kind: nothing a still part reads is missing from it. All settings (with
fetched weather and its faintness put into them), size, room light, font, place and time zone are
always in it. Quote and Habit read the day; Moon and Agenda the minute; To-do and Agenda their file's
text; the record and the spectrum the title and artist; Countdown only whether its date is a date.
The file is asked for at every look, so an edited list still arrives. If a file lands between the key
and the drawing, the layer is drawn once more. One layer a widget, dropped with it, no lock, no unwrap.

The draw counter is raised in `StillLayer::get`, which every real frame goes through.

Shapes (*model*, every kind and mode at 1:4, 1:2, 1:1.3, 1:1, 1.2:1 and 4:1, with the built-in font):
no line cut, no word split, no two lines over each other, nothing in the outer 4 pixels. The floor of
the type is 8 px for a line and 8 to 10 for a block, as before, in a picture of about 359 pixels a
side: 1/22 of the short side on a pillar or a shelf, 1/32 on a door, 1/45 on a square. The smallest reached with the
sample words is 8 px, Status tiles on a 4:1 shelf. That is small from a bed;
`widgets-words-read-from-the-bed` owns it. Longer words of a person's own shrink to the floor and
are then cut with `...`.

People: `peak`, the 0.88, `squeeze` and every ink are unchanged but for the label, which is lower.
Nothing new moves. The spectrum's spokes and ring stay at 3 rises a second or fewer at 180 and 195
(*model*, loudness only, on a door; the sixteen bands were not modelled). A flash test on the scopes
is asked for in `music-widgets-that-dance`.

`words.rs` is also changed by `words-on-the-wall-tell-the-truth` (branch
`worktree-agent-a24d54b108bd3a4da`). Four places collide; keep:

1. The imports: both. `Ink` and `layout::{self, LINE_HEIGHT}` from here, `WidgetConfig`, `WidgetKind`,
   `TODO_ROWS` and `TODO_ROW` from there.
2. Above `todo`: their `todo_words` and `todo_rows`, then one comment for `todo` saying both things
   (what is still to do comes first; on a tall shape an item wraps). In the body keep our
   `if c.tall() { wrapped_item(..); continue; }` and their last row after the loop.
3. Above `message`: our `wrapped_item` whole, then their comment and their body of `message`.
4. Above `weather`: one comment saying both. In the body their early `return`, then our `below`.

The key needs nothing more for their change: it reads the same file and settings.

After part 1 these are free to start: `widgets-sharp-at-the-projectors-size`,
`countdown-starts-at-the-next-new-year`, `widgets-are-easy-to-find-and-set` and
`clocks-with-an-hour-moment`, rightly. Also `music-widgets-that-dance`, `widgets-with-an-ending` and
`home-widgets-worth-a-wall`, which redraw what `widgets-sharp-at-the-projectors-size` will rescale:
better after it. And `every-alphabet-and-emoji`, which edits the same two functions as
`widgets-skip-letters-the-font-lacks` and says the opposite of a letter that cannot be drawn (show
the box, never drop it): it should wait for that one, and one of the two must change its words.

Most likely to fail in a build: the pixel bounds in the shape tests, which nobody has seen a picture
for. Verdict: ready for the proving lane once the owner's branch has been compared.
