# docs-dead-labels-and-the-list-that-excuses-them: check-docs refuses an excused name the app no longer has, and the old names in the guides are put right

Part of this was run and part was not. An earlier version of the check was built and run several
times, and its findings are what the guides were corrected from. The last edits to
`xtask/src/docs_labels.rs` and all the new tests were never compiled. The final lists were checked
only by a throwaway Python copy of the rules, which found nothing left.

This changes a gate of CI, so somebody who did not write it has to review it.

## Files changed

- `xtask/src/docs.rs`, `xtask/src/docs_labels.rs`: the check of `docs/ordinary-names.txt`; tests
  left out of the app's strings; the README read but for "Two-minute start"; a literal with
  placeholders has to carry the name; emphasis read over the end of a line.
- `xtask/src/site_docs/mod.rs`, `names.rs`: the same rule for what is a test, so `test_shot.rs`,
  a card of the app, is read.
- `xtask/src/docs_labels_tests.rs`, `docs_tests.rs`: tests.
- `docs/ordinary-names.txt`, `docs/terms.json`, the guides, `README.md`, `CONTRIBUTING.md`,
  `docs/STYLE.md`, `CHANGELOG.md`.
- The number of looks is no longer written by hand: `README.md`, `docs/design/looks.md`,
  `site/index.html`, `.portfolio/project.json`, and the test that pinned it in
  `crates/lumap-core/src/looks.rs` is gone. `check-docs` already refuses a wrong number of looks
  if one is written again (`count_rules`).

`site/docs/`, `site/docs.html`, `docs/reference/glossary.md` and `site/docs/search.json` are made
from these and are stale: run `cargo xtask docs` and commit what it writes.

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p xtask -E 'test(/docs/)'`

- `a_few_letters_of_a_literal_do_not_vouch_for_another_name`: before, `"{n} solids"` matched
  "Patterns & Solids".
- `a_name_over_the_end_of_a_line_is_read_whole`: before, lines were read one at a time.
- `what_only_a_test_says_is_on_no_screen`: `without_tests` and `is_for_tests` are new.
- `an_ordinary_name_the_app_no_longer_has_is_refused`: the made-up stale entry; the check is new.
- `a_section_left_out_keeps_the_lines_of_the_others`: `without_section` is new.

Then `cargo xtask docs`, `cargo xtask check-docs`, `cargo xtask check-site-docs`,
`cargo clippy -p xtask --all-targets -- -D warnings`, and
`cargo nextest run -p lumap-core -E 'test(/looks/)'`.

## To check by hand in the app

- Paint with a controller: a click of the stick centres the aim (`docs/rig/controllers.md` now says
  so, from the hint on the card).
- `Ctrl+K`, "Lab automation: running": it pauses, and the line then says "Lab automation: paused".

## To check on the real rig

Nothing.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- `template_matches` in `xtask/src/docs_labels.rs`: rewritten after the last build. The borrows of
  `pieces` and `values.into_iter().all(known)` are the likeliest to be refused.
- `without_tests`: relies on rustfmt closing an item with `}` at the edge of the file; a module of
  tests that is indented is still read as the app.
- How long the check takes: it took 40 s here before it looked literals up in a set, and longer on
  a busy machine.
- `docs/ordinary-names.txt`: a name listed because it stands on a page would fail
  `check-site-docs` if the real reader of Markdown sees it otherwise than the Python copy did.

## Left on the to-do

README's "Two-minute start", a What's new page for the unreleased version, CONTRIBUTING.md and
CLAUDE.md against `coverage.rs` and CI, and "Show playlist" in `docs/terms.json`.

## Second reading 2026-12-22

Read against the source, not built. The rules of `check-docs` and most of those of
`check-site-docs` were copied into a throwaway Python script and run over this branch, over its base
and over a trial merge with `prove`: 3340 names on this branch and on the merge, none missing, no
stale entry. The same rules find 58 dead names and 36 stale entries in the guides as they were at
the base. The script is a copy, so this is no proof that the Rust compiles or passes.

Checked:

- The deleted `the_docs_count_the_looks_right` read no document: it only pinned 59. `count_rules`
  compares every "N looks" and "N built-in looks" in the README, the guides, `site/*.html` and
  `.portfolio/project.json` with `LOOKS.len()`, and `parity_all_content.rs` still wants at least 57
  looks. Not restored. One gap, which was there before: `stale_counts` reads a line at a time, so a
  number at the end of a line and "looks" on the next is not seen.
- `template_matches` read as a compiler: nothing found that would be refused.
- An indented `#[cfg(test)] mod`: there is none in `crates/` today. The indented test-only
  functions are still read as the app; leaving them out too changed no result.
- The new wording on the pages, against the app, the phone remote and the installer: found, spelled the same.
- `site/docs`, `site/docs.html` and the README's "Two-minute start" are untouched.

Fixed:

- `"The {} on {}"` vouched for any longer name with "on" in it, even inside a word. Two fixed pieces
  must now be a quarter of the name. A full stop that ends a literal is no longer looked for.
- A name that is a whole literal is found in the set. Nearly all are, so the long search
  over every string runs for about one name in twelve.
- A test-only function whose arguments take several lines is left out as well.
- "The wall is black. Blackout is on." is two strings of the app, so it is two names on its two pages.

For the lane, first:

    cargo check -p xtask --all-targets
    cargo clippy -p xtask --all-targets -- -D warnings
    cargo nextest run -p xtask -E 'test(/docs/)'
    cargo xtask docs
    time cargo xtask check-docs
    cargo xtask check-site-docs

Most likely not to compile: `template_matches` (`last_mut`, and `known` moved into `all`),
`without_tests` (`by_ref().find` inside the `while let`), `block_emphasis` (the chained iterators).

The merge with `prove` conflicts in `docs/plans/todo-list-consistency-2026-12-22.md`, where this
branch only turned one long dash into `-`: keep `prove`'s text, with `-` for the dash.

`docs/plans/untested/README.md` lists the CI gate among what is never written first, so this must be
built and run before it lands anywhere shared.

## Proved 2026-12-22

Run on 2026-12-22 on the merged batch (copilot, overgrowth, draw-thread, docs, clocks):

- `cargo check --workspace --all-features --tests`: `Finished` in 8m 55s, no warning.
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`: `Finished` in 2m 35s, exit 0.
- `cargo nextest run -p lumap-vision -p lumap-session -p lumap-core -p xtask --all-features --no-fail-fast`:
  `3507 tests run: 3490 passed (3 slow), 17 failed, 10 skipped`. 15 of the 17 are in CI's list of failures on the
  base; the other two were this batch's and are fixed (`prints`, `names_tests`).
- After those fixes: `cargo nextest run -p xtask --all-features`: `105 tests run: 105 passed`;
  `cargo xtask check-docs`: `docs agree with the code`; `cargo xtask check-site-docs`: `current (109 files)`.
- The build folder began as hard links to another worktree's, so the logs were checked: every lumap crate was
  compiled from this worktree, and the libraries the tests linked are not shared.

Fixed: `names_tests::the_real_app_has_names_and_its_tests_have_none` refused any file with "test" in its name. This
change reads `test_shot.rs`, a card of the app, on purpose, so the old assertion was wrong; it now asks `is_for_tests`,
and checks that *Test shot* is found. Pages regenerated (34 files).

Review: `check-docs` takes about 5 s of processor time (its 21 minutes on the clock were the wait for a build slot).
It passes on the tree with the other changes merged. The deleted `the_docs_count_the_looks_right` only pinned the
number 59; `count_rules` compares the pages with the list. In the consistency plan `prove`'s text is kept, with `-`
for the one long dash.

### On CI, 2026-12-22

Run 51139162472 on `96ba870a` (branch `todos/lead-batch1`): *Format, clippy, docs*, *Website* and *Licences* pass.
Linux tests, all features: `6262 tests run: 6225 passed, 37 failed, 18 skipped`. The 37 names are the 37 that fail on
the base; none is new. Windows and macOS were not run.
