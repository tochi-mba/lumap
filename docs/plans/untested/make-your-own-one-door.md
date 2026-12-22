# make-your-own-one-door: the saved form (core half only)

Written 2026-12-22 by reading. Not compiled, not run.

## Files changed

- `crates/lumap-core/src/made/mod.rs`: `MadeThing`, its kinds, licences, reading, writing, problems.
- `crates/lumap-core/src/made/inputs.rs`: `RoomInput`, what each carries, what each needs.
- `crates/lumap-core/src/made/tests.rs`
- `crates/lumap-core/src/lib.rs`: the module and its line.
- `todo/make-your-own-one-door.md`, `CHANGELOG.md`

The show file and its schema are untouched, and nothing here reads or writes a file: it is text in,
text out. Choosing the file and saving it safely is left for a change that is built first.

## Tests written

`cargo nextest run -p lumap-core --all-features -E 'test(/^made::/)'` runs all of them:

- `a_saved_thing_reads_as_it_was_written` (the literal file)
- `a_thing_goes_to_text_and_back_unchanged`
- `every_kind_licence_and_input_survives_the_file`
- `what_it_needs_comes_from_the_inputs_it_names`
- `every_input_says_what_it_carries`
- `unknown_kinds_inputs_licences_and_keys_are_refused_by_name`
- `everything_wrong_is_said_at_once`
- `a_value_of_the_wrong_sort_is_said_in_words`
- `a_newer_form_and_a_broken_file_each_say_so`
- `a_thing_with_something_wrong_is_never_written`
- `keeping_asks_for_a_name_and_sharing_for_the_rest`
- `a_strangers_words_are_cut_short_and_made_printable`

Then `cargo clippy -p lumap-core --all-features --all-targets -- -D warnings` and the 95 % floor.

## To check by hand in the app

Nothing: the app does not reach it.

## To check on the real rig

Nothing yet.

## Least sure of

- The line number in the broken-file test: that toml 0.9 points `name = = 3` at line 3.
- Tests that compare several sentences expect the keys of a TOML table in alphabetical order. That
  holds while no crate in the build turns on toml's `preserve_order`; only the workspace's own
  manifests were searched for it.
- That writing `Written` (a struct with a map of tables and a borrowed `toml::Table`) puts sections
  after plain keys. The writer's `document/map.rs` was read and buffers them apart.
- Clippy's pedantic set on `const { &[...] }` in `RoomInput::fields`.
- `recipe` is carried unchecked, on purpose: a web address or an outside path in it is not refused.
- Choices of mine, not measured or asked: `hands` as an input beside the eight (the to-do names it),
  a whole-number version, the four licences, 60 and 140 letters.
- The mood's `energy` and `cheer` are the companion's (`MoodOutput`); no mood of the room itself exists.

## Left on the to-do

The file, the door in the Library, each step's recipe, filling the inputs each frame, the guide.

## Second reading

2026-12-22, by reading only: nothing was compiled or run. Verdict: **ready for the lane**.

Checked against the source:

- **toml 0.9.12** (the version `Cargo.lock` gives lumap-core): every call used (`from_str`,
  `Table::remove`/`keys`/`contains_key`/`is_empty`, `Error::span`/`message`, `to_string_pretty`)
  has the signature the code expects. Nothing uses `deny_unknown_fields`; the reader takes each
  known key out of the table and refuses what is left, at the top and under each input.
- **Key order**: alphabetical today. `Cargo.lock` lists `indexmap` under toml 0.9.12, which looks
  like `preserve_order` but is only its `std = ["indexmap?/std"]`. No manifest of ours turns
  `preserve_order` on, and no other package depends on this toml.
- **Line number**: right. The parser reports "extra `=`" with the span of the second `=`, and the
  sink keeps the first error, so `name = = 3` is line 3.
- **Sections after plain keys**: right. The serialiser keeps each table's own lines apart and
  prints the tables in order.
- **`const { &[...] }`**: fine in a `const fn` on the pinned 1.97 and on the 1.95 minimum; each arm
  widens to the slice the function returns. It is needed: a call to `field` is not promoted.
- **Refusals**: unknown kinds, licences, inputs and keys, wrong sorts and a newer form are all
  refused. Only `recipe` is carried unread, as the module says.
- **Files and the show's schema**: no file is read or written, and `project/` is untouched.
- **Field types** agree with `RoomFields`, `Lamp`, `AudioPulse`, `ShowHour::hour` and `MoodOutput`.
  Live music has no frequency bands (`pulse.rs` says so; the 16 bands in `audio/parts.rs` are for
  reading a whole song). `Lamp` has no brightness; a light bar's brightness setting is already in
  its colour (`state/lamps.rs`).

Fixed, `crates/lumap-core/src/made/tests.rs`, both so that key order does not matter:
`a_value_of_the_wrong_sort_is_said_in_words` sorts the two sentences about `[inputs]`, and
`a_strangers_words_are_cut_short_and_made_printable` looks for each sentence wherever it is, and
now asks for exactly 40 letters.

Coverage: every line is reached except the three of `const fn field` (`inputs.rs` 85 to 87), which
runs only while compiling. Far inside the 95 % floor.

Would each test fail? All need the new module. Beyond that:

- `a_saved_thing_reads_as_it_was_written`: fails if any key is dropped or renamed.
- `a_thing_goes_to_text_and_back_unchanged`: fails if a field or the recipe is not written.
- `every_kind_licence_and_input_survives_the_file`: fails if two names clash or `ALL` misnames one.
- `what_it_needs_comes_from_the_inputs_it_names`: fails without the sort, the dedup or the filter.
- `every_input_says_what_it_carries`: the weakest. It pins only the lamp's `place`; a wrong type on
  any other field passes.
- `unknown_kinds_inputs_licences_and_keys_are_refused_by_name`, `everything_wrong_is_said_at_once`,
  `a_value_of_the_wrong_sort_is_said_in_words`, `a_newer_form_and_a_broken_file_each_say_so`,
  `a_thing_with_something_wrong_is_never_written`, `a_strangers_words_are_cut_short_and_made_printable`:
  each fails when the check it names is taken out.
- `keeping_asks_for_a_name_and_sharing_for_the_rest`: fails if a missing line, maker or licence is
  not asked for.

For the lead, not changed:

- `people` and `hands` need only "a camera". Today both are measured in camera pixels
  (`Seen` in `vision.rs`), so a place in the picture also needs a scan's map and a camera whose delay is
  known, and hands need the tracking models (`hands_missing`). `needs()` gives one need an input,
  so a tile would promise too much. Settle it before a tile shows these words.
- `mood` needs nothing by this list, but the only mood is the companion's.
- `from_toml` takes form 1 only. Whoever raises `FORM_VERSION` must keep form 1 readable: as it
  stands, raising the number alone would refuse every file already saved.
