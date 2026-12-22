# a-show-that-will-not-open-says-so: a show that will not open at start opens lumap on a card, never a silent exit

Not built and not run. It touches how a show starts and opens autosaves and earlier versions,
which the README of this folder puts in the kind that is built, tested and reviewed by a second
agent before it lands.

## Files changed
- `crates/lumap-app/src/editor/opening.rs` (new: every open error's words, `first_show`, `launch_with`, the card's choices, unit tests)
- `crates/lumap-app/src/editor/panels/start/not_opened.rs` (new: the card)
- `crates/lumap-app/src/editor/{mod,frame,frame_actions,playlist,shortcuts}.rs`, `panels/{mod,start}.rs`, `panels/start/tests.rs`
- `crates/lumap-app/src/editor/ui_tests/{mod,not_opened_tests}.rs`
- `crates/lumap-session/src/versions.rs` (`newest_that_reads`) and `versions/tests.rs`
- `crates/lumap-session/src/state/{mod,session,versions}.rs` (`RECOVERED`, `Editor::open_newest_version`)
- `CHANGELOG.md`, `docs/reference/troubleshooting.md`, `docs/ambient/after-a-restart.md`; run `cargo xtask docs` for the generated `site/docs` pages.

## Tests written (name, and the exact command that runs them)
- `cargo nextest run -p lumap-session --all-features -E 'test(the_newest_version_that_reads)'`: fails without `newest_that_reads`; a broken copy is passed over, and another show's copies are not offered.
- `cargo nextest run -p lumap-app --all-features -E 'test(/not_opened_tests|opening::tests/)'`:
  - a damaged file, one from a newer lumap and a missing one each open the welcome page with the card (before, `first_show` returned an error and lumap ended);
  - Choose another, Start a new show, the autosave, the earlier version, Put this note away and Escape each do their work, and the broken file keeps its text;
  - Escape closes a sheet over the card first, then the card (fails if the card reads the key itself, as the shortcuts take it first);
  - started with `lumap show`, nothing goes live and no projector window opens;
  - opening a broken file from inside lumap says the plain sentence first (before, parser text);
  - unit tests of the words for each kind of failure.
- Neighbours to run too: `test(/startup_tests|start_page_tests|core_tests|versions_tests|shortcut_tests|playlist/)`, then clippy for both crates.

The UI tests call `first_show`, `launch_with` and `welcome`, the functions `run` calls; none starts the real binary, which needs a display.

## To check by hand in the app
- Break a copy of a show in a text editor and double-click it: the card, each button, Tab, Enter and Escape.
- `lumap show broken.lumap.toml` and `lumap show --start-up` with the last show broken.
- Save after opening the autosave or the earlier version: the show opens normally afterwards.
- With a never-saved draft also waiting, *Recover autosave?* comes up over the card. After Recover, the card's autosave and earlier-version buttons ask to save first.

## To check on the real rig
- Start with Windows on, the show broken, restart: the projector shows no card and no editor.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)
- `not_opened.rs`: the `way_out` closure keeps `first` borrowed while `ui` is passed in; the focus is asked for once, in the first frame, and `ui.id()` is assumed the same each frame.
- `not_opened_tests.rs`: `editor.status` is read three frames after opening; something per frame may have replaced it. The long details label is looked up by its whole text.
- `open_newest_version` opens its films and pictures at once (`with_cameras`), not on threads as `Editor::open` does, so a big show may hold the window for a moment. The autosave way does the same.
- `opening.rs`, `open_autosave_of`: the show is adopted after `recover()`, not before as when Recover is pressed; read, not tried.
- `versions.rs`: `listed()` is trusted to mark another show's copies.

## Left on the to-do
- Marking the file in *Recent shows*, the same buttons for a failure from inside lumap, and a test of the real binary: `todo/a-recent-show-that-will-not-open-is-marked.md`.
- `lumap show` with no file skips a last show whose file is gone and starts the one before it, as it did already.
- The first button says *Open the earlier version from …* and opens the newest one that reads; the others are in Menu > Earlier versions.

## Second reading 2026-12-22

Read, not built and not run. Checked: every name, type and visibility the diff uses (egui 0.37,
kittest, `Launch`, `Editor`, `Store`, `autosave`); every path from the card to a write, rename or
delete; going live from a file that did not open; what the details text can hold; the to-do list
(`todo.py check`: well formed).

Fixed:
- **The demo could go live.** After lumap restarted itself in the middle of a show, `Launch::resumed`
  was still set when the file did not open, and `LumapApp::new` put the show it starts with on the
  projectors (before this change lumap ended there). `launch_with` drops it now.
- **Quit without saving deleted the autosave.** After *Open the autosave* it is this editor's, so
  "without saving" removed the only copy of a show whose own file does not open.
  `give_up_autosaves` keeps every autosave while that file does not open.
- **A show from a newer lumap was saved over without a question** once its autosave or an earlier
  version was open: `parts_lost` says nothing of a file too new to open. `lost_by_saving_over` does,
  so the existing question (*Save as a copy*) comes up.
- An autosave set aside from *another* show this file held before is no longer offered as this one's.
- The parser quotes the broken line, which could hold a home's address or a camera's password.
  `parse_words` gives such a line by number only.

Decided by the lead and written in (not built, not run; nobody else has read this part):
- **A file that does not open is never written over before a copy of it is kept.**
  `Before::keep_around` (`versions.rs`) refuses, for the app, a live show and `lumap migrate`/`new`
  alike; the app then offers *Save as a copy* (`newer_file.rs`, `Ask::Left`), and a live show goes
  on in a copy beside it. This covers *Save and drop them* and Save As onto such a file too (Save
  As says it as an error, without the question). A healthy file another program holds for a moment
  counts as one that does not open: Save is refused until it can be read.
- **The timer never writes over the autosave that was opened.** `hold_opened_autosave` makes it
  nobody's to write over; the first timed autosave moves it to `<show>.other.autosave` with
  `autosave::keep_aside`, the code that does so when an earlier version is opened. If it cannot be
  moved, the timed autosave is skipped and the status line says why. A save deletes it.
- Where the next Save writes: on the to-do `a-recent-show-that-will-not-open-is-marked`.

Still open: `doc.try_into()` errors in `repair.rs` may quote one wrongly typed value.

Judged by reading, for the lane to prove: the `way_out` closure should compile (`first` is not used
after it); the one-time focus depends on the first frame; `Editor::recover` before `adopt_services`
touches nothing the services bring.

Run first:
1. `cargo check -p lumap-core -p lumap-session -p lumap-app --all-features --tests`
2. `cargo nextest run -p lumap-core --all-features -E 'test(a_line_that_may_be_private)'`
3. `cargo nextest run -p lumap-session --all-features -E 'test(/newer_file|two_windows|versions|private_here/)'`
4. `cargo nextest run -p lumap-app --all-features -E 'test(/not_opened_tests|opening::tests|autosave_tests|newer_file_tests|startup_tests|versions_tests/)'`, then `-E 'binary(cli_versions) + binary(cli)'`
5. `cargo xtask docs` (`site/docs` is stale until then), then clippy for the three crates.

Most likely not to compile or pass: `panels/start/not_opened.rs` (the closure in
`horizontal_wrapped`); `not_opened_tests.rs` (label lookups, the details text, the status read after
opening); `private_parts.rs`, the new test's line numbers, which rest on where `toml` puts its spans.

After the lead's decisions, look here first too: `make_way_for_autosave` (the tuple pattern that
borrows `self.autosave_opened` mutably) and `looked_at` in `versions.rs`.
