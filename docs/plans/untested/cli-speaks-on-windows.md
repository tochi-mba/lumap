# cli-speaks-on-windows: `render --cue` and `--at`, and `validate` with the line, the column and `--json`

Part of the to-do. The Windows console itself is not done: see the end.

What the audit said, checked against the code: a syntax fault already named its line and column
(inside a message of several lines); a wrong value did not. The rest of the audit holds.

## Files changed

- `crates/lumap-app/src/cli_moment.rs` (new): puts a show at a cue or a second, with `CueRunner`.
- `crates/lumap-app/src/cli_faults.rs` (new): finds the line, column and field; the JSON line.
- `crates/lumap-app/src/cli.rs`, `main.rs`, `cli_help.rs`: the flags, and what calls the two.
- `crates/lumap-app/src/editor/docs_reference.rs`: the page's paragraph on Windows terminals.
- `crates/lumap-app/tests/cli_moments.rs` (new; `tests/cli.rs` is 988 lines, over 1000 with these).
- `docs/reference/cli.md` (edited by hand to what `cargo xtask reference` should write),
  `docs/reference/project-file.md`, `docs/reference/troubleshooting.md`, `CHANGELOG.md`.
- The pages under `site/docs` need regenerating: `cargo xtask docs`.

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-app --all-features --test cli_moments`. Without the change every one
fails: the flags do not exist, or stderr has no `file:line:col`.

- `render_draws_the_cue_asked_for`
- `render_says_which_cues_there_are_and_takes_one_moment`
- `render_draws_the_second_asked_for`
- `render_moves_the_looks_on_to_the_second_asked_for`
- `validate_says_the_line_and_column_that_stop_a_file`
- `validate_json_prints_one_object_for_each_thing_found`

`cargo nextest run -p lumap-app --all-features -E 'test(/cli_faults/) + test(/docs_reference/) + test(/launch_tests/)'`

- `a_missing_field_and_a_version_that_is_no_number_have_a_line`, `an_old_file_is_told_without_a_line`
- `the_committed_pages_are_what_the_code_says` (there before): that the page was edited right.

The tests that were there: `cargo nextest run -p lumap-app --all-features --test cli --test cli_private`.

## To check by hand in the app

- `lumap render show.lumap.toml --cue 2 --out frames` against the same cue in the editor.
- On Windows, in cmd and in PowerShell: `lumap validate show.lumap.toml 2>&1 | more` prints. The
  command page now says it does; if it does not, take the sentence out.

## To check on the real rig

Nothing: no light, camera or projector window is touched.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- `cli_faults::find` reads the text again straight into `Project` for its place. If `Project`
  ever reads a wrong value without failing there, the place is not known and the old message is
  given. For a wrong value inside a tagged content (`[[sources]]`) serde keeps the value first,
  so the line is likely the content's header, not the value's own.
- The field's name comes from comparing two messages of the `toml` crate (0.9.12); when they
  differ, the sentence says "this value" and the line is still right.
- The old widget files with two `kind` lines are read with the second renamed: a fault on that
  very line is told two columns too far right.
- `--cue 3` plays cues 1 to 3 in order, as a show does. Clicking cue 3 in the editor applies only
  cue 3 to what is up; for cues that store everything (what lumap stores) both look the same.
- `--at`: cue hits, fades and follow-ons use the app's runner, but songs do not sound in a
  render, so looks that move with music are drawn as without it. The pre-show countdown is not
  drawn. A show saved with Blackout on renders black, as before.
- Every other failure is as it was: the reason is on stderr and the exit code is 2, also with
  `--json`, where the same fault is an object on stdout too. No colour and no cursor moves are
  printed. Paths are printed as they were typed, never made whole.
- The half-faded pixel is only held between 20 and 235, because the exact value depends on the
  colour space the blend is done in, which was not read.

## Left on the to-do

- The console on Windows. It needs `AttachConsole`, which nothing in the tree offers safely. A
  small console binary installed as `lumap.com` needs no crate and also makes the terminal
  wait; else the crate to look at is `win32console` (not checked). The to-do has both.
- Films at `--at`; a line for faults that `Project::validate` finds; `schema_version = 2` in the
  examples and docs; `docs/developers/build.md`; xtask naming a missing tool.
