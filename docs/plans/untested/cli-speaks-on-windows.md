# cli-speaks-on-windows: validate says where, and the guide says the current schema version

Written 2026-12-22 by reading. Not compiled, not run. Two of the to-do's parts, in one commit:
`lumap validate` names the file, line and column, and the guide and examples say
`schema_version = 2`.

## Files changed

- `crates/lumap-app/src/cli.rs`: `validate`, and two private functions, `place` and `unreadable`.
  A file that cannot be read ends with `error: show.lumap.toml:14:9: reason` on stderr (the
  `error: ` is main.rs's, as before). Every warning and error on stdout starts with the file.
  Exit codes are as they were: 2 cannot be read, 1 errors, 0 none. No other command changed.
- `crates/lumap-app/tests/cli_validate.rs` (new: `tests/cli.rs` has 988 lines).
- `docs/reference/troubleshooting.md`: what it says about the line is now what happens.
- `README.md`, `docs/reference/project-file.md`, `examples/two-projector-demo.lumap.toml`,
  `examples/atelier-room-game.lumap.toml`: the version number, one line each.
- `CHANGELOG.md`, the to-do's notes.

The lane runs `cargo xtask docs`: two pages under `docs/` changed. `docs/reference/cli.md` did not.

## Tests written

`cargo nextest run -p lumap-app --all-features --test cli_validate`

- `a_file_that_is_not_toml_is_told_by_line_and_column`
- `a_value_of_the_wrong_type_is_told_by_line_column_and_field`
- `a_column_after_letters_of_more_than_one_byte_is_the_one_an_editor_shows`
- `an_older_file_is_never_given_the_place_of_another_fault`
- `what_is_wrong_in_a_file_that_reads_names_the_file`
- `a_token_on_the_broken_line_is_not_printed`
- `the_guide_and_the_examples_say_the_schema_version_lumap_writes`

Beside them, what the change could break:
`cargo nextest run -p lumap-app --all-features --test cli --test cli_private --test cli_versions`,
`cargo nextest run -p xtask`,
`cargo clippy -p lumap-app --all-features --all-targets -- -D warnings`.

## To check by hand in the app

- In a terminal on Linux or a Mac: break a line of a show, run `lumap validate`, and go to the place
  it names in an editor. On Windows nothing is printed in the terminal yet (see below).

## To check on the real rig

Nothing.

## Least sure of

- The columns the tests pin (3:10, 5:9, 2:13) come from reading toml 0.9.12 and toml_parser 1.1.5,
  not from a run.
- A value of the wrong type is read a second time, straight into `Project`, because the first
  reading goes through a table that has lost its places. The place is used only when both readings
  give the same reason for the same field, and never for a schema 0 file. A fault inside a source is given the place of the whole `[[sources]]` entry:
  its kind is flattened, and serde drops the finer place.
- A `schema_version` that is negative or not a number, or newer than this lumap, gets the file and
  the reason but no line.
- The four-line picture of the broken line, with its caret, is no longer printed by `validate`:
  the place replaces it. `render` and `migrate` still print it.
- In a widget source written by lumap 0.14.0 or older (two `kind` keys), a column on the second
  `kind` line is two too high.
- A script that looked for lines beginning with `error:` or `warning:` on stdout finds the file's
  name first now. None in the repository does.

## Left on the to-do

`--json`, `render --cue` and `--at`, the Windows console, the TOML comments, the build page and
xtask's missing tools. The to-do's last note says why each was left and how to go on.

## Second reading

2026-12-22, by a reader who did not write it. No cargo was run. An older `lumap` already built in
the main checkout (its `validate` is the code before this change) was run on the test files, to see
the TOML reader's own places and words.

Checked:

- toml 0.9.12: `span()` is a byte range in the text it was given, or none; `message()` has no
  picture. `place` counts lines and letters from 1; CRLF, tabs and a fault at the end of the file
  come out as in an editor (a tab is one letter).
- 3:10 and 2:13 are what the built program's reader prints for these files. 5:9 is by reading only
  (the value's own span, `ValueDeserializer::deserialize_any`): the old program gives no place there.
- Exit codes are as before. No test in `cli.rs`, `cli_private.rs` or `cli_versions.rs` pins words
  that changed: they look for "loading" on a missing file, "newer", "warning: The GO guard was 8"
  and "0 errors", all still printed. `line 8` in `cli_private.rs` is `migrate`, unchanged.
- The examples: `migrate_1_to_2` changes the number and nothing else. Neither file has a schema 0
  field (`size`, `alpha`). The old program validates both, as version 2, with 0 errors and 0 warnings.
- `troubleshooting.md`: only the sentence about validate changed.

Fixed:

- `cli.rs`, `without_value` (new) and `unreadable`: the reason quoted the value. `bearer_token =
  123456789` printed the number (seen in the old program's run, and the new code kept it). The kind
  of value, what was wanted and the field are said now, never the value. A misspelt `kind` is not
  quoted either; its line is given.
- `cli.rs`, `unreadable`: the two readings were compared by reason without the field, and a schema 0
  file could be given a wrong line: with two projectors, the first in the old form and the second
  with no size, both readings say "missing field `width`" and the place was the first one's. The
  field is compared too, and a schema 0 file (or one with no `schema_version`) gets no place.
- `cli.rs`, `place`: a byte order mark no longer counts as a letter on line 1.
- `lumap-core/src/project/migrate.rs`: a `schema_version` that is not a number is not quoted.
- `cli_validate.rs`: two tests added, two changed to the words above.
- A to-do for `render`, `migrate`, the editor and the log, which still quote:
  `opening-a-broken-show-prints-no-secret`.

Does each test fail without the change:

- the three with a place, and the byte order mark: yes, no `file:line:column` was printed.
- the older file: yes, the line began with `loading`; its second half fails on the first commit.
- a file that reads names the file: yes, the lines began with `error:` and `warning:`.
- the token on the broken line: yes, by the place; the old program already kept that token out.
- a value that does not fit: yes, the old program prints it (four of the six were run).
- the schema number: yes, all four files said 1.

Not decided by reading: that it compiles and passes clippy pedantic. In the lane, beside the
commands above: `cargo nextest run -p lumap-core --all-features project` and
`cargo clippy -p lumap-core --all-features --all-targets -- -D warnings`.

Verdict: ready for the lane.

## Third reading (adds no behaviour)

2026-12-22, by a last reader who wrote neither commit. No cargo was run and no code or test was
changed. The `lumap` already built in the main checkout (the code before this change) was run on the
files of the tests and a few more, for the reader's real words; `without_value` was copied into
Python and given each shape below.

Can a value get through `validate` when a file cannot be read? Read against toml 0.9.12,
toml_parser 1.1.5, serde_core 1.0.230 and every hand-written or `try_from` reader in lumap-core:

- `invalid type` and `invalid value`: no. The value stands between the first and the last quote
  before the last `, expected `, and serde always writes that after the value.
- `unknown variant`: no, the misspelt word is dropped. Without its `, expected ` the cut would not
  be safe, but serde leaves that out only for an enum with no variants, and there is none.
- `invalid length 2`: the number is how many were given, not a value.
- `missing field`, `duplicate field`, `did not match any variant`: hold no value.
- lumap's own (`no controller role is called "x"`, `segment "x" may only contain`): cut.
- `expected table key .., but was ..`: cut.
- Text that is not TOML: the parser's words are fixed text and kinds of value; a number too long for
  it says `invalid type: integer` and is cut, a longer one says only that it overflowed.
- `schema_version` that is not a number: not quoted now.

Not a leak by this rule, and left as they were:

- The names in `in ...` are the file's own keys, so a key somebody made up in a table of names is
  printed.
- `schema_version` newer than this lumap prints the number (cut to 32 bits, as before). The guide
  quotes that sentence and a test pins it.
- A file that does read still has its repairs and faults told with ids and numbers.

Also checked:

- `migrate.rs` differs from 241c3d2 in the words of one error only: what is matched, migrated,
  accepted and refused is the same. Nothing in crates, xtask, tests or docs pins the old words.
- Types: `span`, `message` and `set_input` are public; `[char; 2]` can be searched from both ends;
  the slices are cut at one-byte quotes. `cli.rs` has 948 lines. No clippy fault seen.
- Exit codes 2, 1 and 0 as before. `render` and `migrate` call `load_repaired`, unchanged; the only
  difference there is the words about `schema_version`. The new to-do exists, says it is the
  dangerous kind, and `todo.py check` passes.
- CI and the installer scripts read only the exit code of `validate`.
- Tests: each of the nine fails without what it guards. The old program printed the value for all
  six files of `a_value_that_does_not_fit_is_not_printed`, which looks for the marker in stdout and
  in stderr. No assert is inside an `if let`. The places 3:10, 2:13 and line 5 were seen in its run;
  1:8 is its 1:9 less the mark; 5:9 is by reading.

Verdict: ready for the lane.
