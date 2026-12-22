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

## Second reading 2026-12-22

Read against the source; nothing built or run (rustfmt only). The rule was rewritten in Python and
run over 60 made-up lines (40 with paths, 20 without): 11 leaked and 8 were damaged. After the
fixes below, 5 and 6.

Fixed in `report.rs` (so in the saved report too), each with a case in its test:

- `\\?\D:\Clients\Jane\x.png`, as Windows gives a path made whole (scan folders are): was kept whole.
- `D:\Clients/Jane/x.png`, slashes both ways: kept `Clients/Jane/x.png`.
- `/run/media/<name>/` and `/var/home/<name>/`: were kept whole.
- a second profile folder `C:\Users\ada.OFFICE`: became `~.OFFICE\...`.
- a second path in single quotes or brackets, or right after a comma, swallowed the first one's name.

Still gets through: `file:///D:/Clients/Jane/x.png`, `file:///home/adam/x.png`,
`file:D:\Clients\Jane\film.mp4` (glued to a word), `/srv/clients/jane/x.mp4`, `/data/jane/x.mp4`.
The person's own home folder is always `~`, on Linux and macOS too.
Still damaged: a Unix path followed by a word with a slash and no `: ` between (`take.mp4 at
1920/1080` keeps `1080`, the file's name is lost), and an address from outside that begins with
`/home/`, `/media/`, `/mnt/`, `/users/` or `/volumes/` (`/media/play` becomes `play`).

- Two files of one name: a content's failure carries the content's id in the log, and the status
  line and dialogs show the whole path. Some failures are only in the log
  (`waiting unticks in ...`, `cannot keep the cameras' delays in ...`, a scan's list in `tape.rs`):
  there the folder is not said anywhere. In `tape.rs` the person is told the scan is damaged, not
  which file.
- Cost: no regular expression. A line without a slash costs what it did (the camera names'
  copy). A line with one makes about ten short copies on the thread that logs, the frame's included.
- Nothing in the repository reads paths back from log lines (`logs why`, the report, `lq.py`).
- `run.hang`, `run.panic` and `run.ended` go through `Logger::log`. The panic's copy that Rust
  itself prints on the terminal does not.

For the lane, first: `cargo nextest run -p lumap-app --all-features -E 'test(/logging::/)'`. Most
likely to fail: `path_end` in `report.rs`; the imports of `paths::tests`; the closure `begins` in
`file_names_in_line`.
