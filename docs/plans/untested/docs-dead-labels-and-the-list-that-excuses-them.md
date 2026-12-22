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
