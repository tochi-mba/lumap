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
