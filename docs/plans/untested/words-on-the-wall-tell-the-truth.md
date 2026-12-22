# Quote, note, to-do and weather draw nothing they do not know

Written, not built or run. Read against the source only; no picture has been looked at.

## Files changed

- `crates/lumap-sources/src/widget/words.rs`:
  - *Quote of the day* with no lines draws nothing below its title (it drew its accent bar alone).
  - *Message board* with no note draws nothing (it wrote *Send a note from the phone remote* on the wall).
  - *To-do list*: open items first in the order written, then done ones. When not all fit in six rows,
    five items and a last row, *+29 more to do*, or *+2 more done* when only finished ones are left
    out. No items: nothing (it wrote *Nothing to do*). A named file that cannot be read, or has not
    been read yet, no longer brings up the sample list every new widget starts with; words somebody
    typed still stand in for the file, as the guide says.
  - *Weather forecast* with the internet allowed draws nothing until a temperature or *--* comes (it
    wrote *Type the place the weather is for* and *Fetching the weather for ...* on the wall).
- `todo/words-on-the-wall-tell-the-truth.md` cut down to this part, and three new to-dos:
  `new-word-widgets-start-with-nothing-made-up`, `word-widgets-say-why-in-the-inspector`,
  `weather-with-no-sky-is-not-clear`.

## Tests written

All in `words.rs`; run with `cargo nextest run -p lumap-sources widget::words`.

- `a_long_list_shows_what_is_still_to_do_and_counts_the_rest`
- `a_short_list_keeps_its_order_with_the_done_ones_last`
- `a_widget_with_no_words_of_its_own_leaves_the_wall_dark`
- `a_list_from_a_file_is_the_files_or_nothing`
- `a_weather_widget_draws_nothing_until_a_reading_arrives`
- `the_words_keep_inside_the_widget_at_every_shape`
- `the_words_stand_still_at_every_speed_and_with_any_music`

Existing tests, by reading:

- `card_and_editorial_draw_hairlines_not_plates`, `every_widget_renders_non_empty_local_frames`,
  `all_fifteen_widgets_keep_black_margins_and_stay_under_their_peak`: draw the preset words, which are
  not empty, so they still draw.
- `long_words_never_run_off_the_widget`: two long lines, still fitted by `Ctx::line` and `Ctx::block`.
- `the_widget_fetches_only_when_allowed_and_draws_what_came`: the waiting picture is now the title
  alone, still unlike the typed and the fetched ones.
- `a_clock_and_a_wall_widget_are_shown_at_their_sample_moment` (showcase): its blank note is now truly
  blank, still unlike the sample.
- `flash_tests.rs`, `wall_tests.rs`, `parity_all_content.rs`, `every_generator_is_deterministic_and_consistent`
  and the cost test: loop over looks (`GeneratorKind`); no look is touched.

Flashing: nothing here reads the music or moves with time. The picture changes only when the words,
the file, the day or the settings do. No brightness was changed, up or down.

## To check by hand in the app

- No golden case, picture under `docs/images` or pinned pixel test holds one of these widgets (searched
  by kind and by `widget`), so none should change. If one does, look before regenerating.
- A to-do list of forty lines with six ticked: the count row reads as a count, not as a sixth task.
- Tick an item in the file: it moves below the open ones within about two seconds.
- Empty the note and the quotes: only the title (and the *Card* or *Editorial* frame) is left.
- Tick *Allow internet fetch (opt-in)* with no place typed: the wall is blank and the inspector does
  not yet say why (`word-widgets-say-why-in-the-inspector`). Decide if that part should land with this.

## To check on the real rig

- The count row is readable from the bed.
- A weather widget from ticked to first forecast: title alone, then the forecast, and no flash.

## Least sure of

- "+29 more to do" counts only what is still to do, not the done ones also left out. The to-do said
  "+12 more"; that would have counted finished tasks as if they were waiting.
- `the_words_keep_inside_the_widget_at_every_shape` counts box edges by brightness in a picture nobody
  has seen; a wrong threshold would fail there and not in the product. Real widgets are drawn only at
  448x288 and 720x288 today.
- `a_list_from_a_file_is_the_files_or_nothing` uses the one shared file loader and expects the first
  draw to come before the file is read.
- Comparing the typed words with the preset's to know the sample: right only while the sample stays
  word for word. An older sample in an old show would still be drawn.
- `-- Weather in Lagos` is kept as the quiet state of a forecast that could not be had.
- On a very narrow widget a long word in a quote or note is cut across two lines (`wrap_lines` in
  `layout.rs`, another writer's file). Not changed.

## Lines the lane must add

`docs/design/widgets.md` (then `cargo xtask docs`):

- in the table, *To-do list*: "What is still to do first, then what is done, in six rows; when not all
  fit, the last row counts the rest (`+29 more to do`). `[x]` ticked; `[ ]`, `-` or `*` open"
- "When a widget has nothing to show": replace "An empty list says *Nothing to do*." with "An empty
  list shows only its title. The sample a new to-do list starts with is never shown for a file that
  cannot be read."; replace the *Message board* line with "*Quote of the day* with no lines and
  *Message board* with no note: only the title."; in the *Weather forecast* line replace "*Type the
  place the weather is for* until a place is typed, *Fetching the weather for \<place>...* until the
  first forecast." with "only the title until a place is typed and its first forecast has come."

`CHANGELOG.md`, under Fixed: "A to-do list on the wall shows what is still to do first and counts what
does not fit. A quote, note, to-do or weather widget with nothing to say shows nothing, never an
instruction."

## Left on the to-do

- `crates/lumap-sources/src/widget/kinds.rs`: `todo_items` still keeps only eight items. `words.rs` gives
  it one line at a time to get round that. Removing `.take(8)` and "At most eight." from its comment
  lets `todo_rows` pass the whole text.
- The sentences *Type the place the weather is for* and *Fetching the weather for ...* are still made in
  `forecasts.rs` and pinned by its tests, but the wall no longer draws them.
- The three new to-dos above.
