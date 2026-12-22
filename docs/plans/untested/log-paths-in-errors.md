# log-paths-in-errors: a line in the log names a file, not the folders it is in

Done in one place, the logger (`Logger::log` in `logging/mod.rs`): every message and every worded
value passes through `logging/paths.rs` on its way to the two files, the terminal and
`GET /lab/logs`. No call that logs was changed. The cutting is the report's own, shared, not copied.

What is kept, and what is not:

- a file: its name. A file inside the open show's folder: its path from that folder on, except
  when the show lies at the top of a disk or in a folder the home folder is in (then the name only).
- the home folder anywhere else in a line: `~`.
- to find the file: the status line and the dialogs still show the full path. They are on the
  person's own screen.
- nothing else in the line changes. Song names and tokens are not looked for here (the report does).

The to-do's "1 errors" is not true any more: `why.rs` has `counted`, and `why_tests.rs` checks
"1 error". Nothing was changed for it.

## Files changed

- crates/lumap-app/src/logging/paths.rs (new), mod.rs, report.rs
- crates/lumap-app/src/editor/flight.rs (one line: which show is open)
- docs/developers/logs.md, docs/adr/0014-flight-recorder.md, CHANGELOG.md
- `cargo xtask docs` must be run: `site/docs/developers/logs.html` is stale.

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-app --all-features -E 'test(/logging::/)'`

- `logging::paths::tests::an_error_that_ends_the_run_is_logged_with_the_file_s_name_only`: through
  the logger, a Windows and a Unix path, both files read back. Without the change the path is whole.
- `logging::paths::tests::only_the_folders_of_a_whole_path_go_and_the_rest_of_the_line_stays`
- `logging::paths::tests::a_file_in_the_show_s_folder_keeps_its_path_from_there`
- `logging::report::tests::every_absolute_path_is_cut_to_its_file_name`: one case added, the words
  after `path: ` stay. Without the change they are cut up to their last slash.

## To check by hand in the app

- Run `lumap render <a show that is not there>`: the error on the terminal has the full path as
  before (`error: ...`), and `run.ended` in the log has the name only.
- Open a show with a missing picture beside it: the log says `media/...`, the screen as before.

## To check on the real rig

- Search a Windows log for the account's name after an evening: nothing found.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- `report.rs` is shared with the saved report, so two small changes reach it: a path now ends at
  a colon with a space after it, and the home folder is not matched inside a longer name
  (`/home/ada` in `/home/adam`). Both keep the report's tests by reading.
- What still gets through: on Mac and Linux a path is known only under `/home`, `/Users`,
  `/Volumes`, `/media`, `/mnt` or the home folder (the report's rule), so `/srv/x/y.toml` stays
  whole; another account's path glued to a word (`file:///home/other/x`) stays; a folder with the
  person's name inside the show's folder stays.
- What can be lost: a Unix path followed by words with a slash and no `: ` between them
  (`/home/a/x.png and/or y`) is cut up to the last slash. Chosen because folders may hold spaces,
  and losing a word is better than keeping a name.
- A crash's stack shows `mod.rs:12` without its crate's folder; the function's name is on the line
  above.
- The open show's folder is noted by the frame (`flight.rs`), so lines written while a show is
  still opening have the name only.
- `logging/mod.rs` is at 998 lines of the 1000 allowed.
- The visibility of `queue::tests::Paper`, `start` and `Logger`'s fields from `paths::tests`.

## Left on the to-do

Nothing but the proving.
