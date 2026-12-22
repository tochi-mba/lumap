# shelf-a-page-of-things-to-get

Written 2026-12-22, no Rust built or run. The Shelf's form, its generator and check, and its page,
which is empty. The page script, its tests and the site checker were run (results below).

## Files changed

- New `xtask/src/shelf/`: `mod.rs` (the commands, `index.json`, the sitemap), `thing.rs` (the form
  and its checks), `page.rs` with `page.html` and `empty.html` (the page), `sha256.rs`, `tests.rs`.
- `xtask/src/main.rs`: `shelf`, `check-shelf`, and one line in `ci()`.
- `xtask/src/site_docs/mod.rs`: `markdown`, `picture`, `version`, `REPOSITORY`, `ADDRESS` and
  `is_date` are `pub`, so the Shelf uses them instead of copies.
- `xtask/Cargo.toml`, `Cargo.lock`: xtask reads `toml` (0.9, which lumap-core already has).
- New `site/shelf.js`, `site/shelf.css`; made: `site/shelf/index.html`, `index.json`, `sitemap.xml`.
- `site/robots.txt`, `scripts/check_site.py`: the Shelf keeps a sitemap of its own, so
  `cargo xtask docs` and `cargo xtask shelf` never write the same file.
- `docs/developers/shelf.md`, `docs/nav.json`, `.gitattributes`, `CHANGELOG.md`.

## Tests written

Not run (Rust, `xtask/src/shelf/tests.rs` and one in `page.rs`):
`cargo nextest run -p xtask -E 'test(/shelf::/)'`

- `a_checksum_is_the_published_one`
- `the_shelf_of_this_repository_is_current`
- `an_empty_shelf_says_so_and_offers_nothing_to_look_through`
- `a_card_says_what_the_thing_is_and_needs_and_links_to_its_file`
- `the_index_has_what_lumap_needs_to_fetch_and_check_a_file`
- `the_check_fails_on_a_stale_page_and_on_a_file_nothing_makes`
- `a_thing_that_leaves_something_out_is_not_listed`
- `every_wrong_word_is_named_at_once`
- `a_key_nobody_reads_is_a_mistake`
- `missing_and_wrong_files_are_named`
- `a_heavy_picture_and_a_film_with_sound_are_named`
- `a_show_that_does_not_open_is_not_listed`
- `a_thing_adds_one_line_to_the_page_and_to_the_index`
- `a_size_is_never_less_than_it_is` (in `page.rs`)

Also to run: `cargo clippy -p xtask --all-targets -- -D warnings`, `cargo xtask check-shelf`,
`cargo xtask check-docs`, then `cargo xtask docs` (it makes the website's page of
`docs/developers/shelf.md`; until then `check-site-docs` fails).

Run while writing:

- `python3 scripts/check_site.py`: "site checks passed".
- `python3 -m unittest discover -s tests/site -p "test_*.py"`: 24 tests, OK, among them the new
  `test_a_folder_may_keep_its_own_sitemap_when_robots_names_it`.
- `node --test` with the CI's coverage flags on `tests/site/*.test.mjs`: 68 pass, 0 fail, 100 %
  of lines, branches and functions. New: `tests/site/shelf.test.mjs`.

## To check by hand in the app

Nothing: no app code. On the website: `site/shelf/index.html` in a browser, by keyboard and on a
phone. It was looked at in headless Chromium, empty at 1200 px and with three made-up cards (written
by hand to match `page.rs`) at 1200 and 500 px. No real film has been played on it.

## To check on the real rig

Nothing.

## Least sure of

- `site/shelf/` was made by a small script from the same `page.html` and `empty.html`, not by the
  command. If `the_shelf_of_this_repository_is_current` fails, run `cargo xtask shelf` and read
  the difference.
- The line added to `Cargo.lock` was written by hand.
- `bytes.get(4..8) != Some(b"ftyp")` in `thing.rs` counts on the coercion that
  `site_docs/picture.rs` counts on for `WEBP`.
- `Thing::film` is never read, so it has `#[allow(dead_code)]`. The words of serde's errors
  ("missing field", "unknown field") are matched in two tests.
- Clippy: `wrong_words` in `thing.rs` is near the limit of 100 lines.
- The names check of `cargo xtask docs` was read, not run, against the new docs page.
- The film builder's form: `version` is a whole number from 1 here, `[film]` is let through
  unread, and the limits are 80 x 1024 bytes for the still and 1536 x 1024 for the film. If its
  limit for a film is larger than that, the two must be made one.
- `sha256.rs` is a second copy of the updater's digest. One in `lumap-core` would serve both, but
  that moves updater code, which is never written first.
- The kinds are the to-do's. Its claim that they are the Library's words is not true of all: the
  Library's filters say "Room FX", "Light", "Creatures & 3D" and "Project Media".
- The to-do's "cost" was read as how heavy a thing is to run, since everything is free.

## Left on the to-do

- The files' release. A card links to the release tagged `shelf`, and nothing puts files there or
  sees that they are there. Before the first thing: make it a pre-release (the download button and
  the updater take the latest release) and add the upload, or a check that the file answers.
- Things: the Shelf is empty, because the form of a made thing (make-your-own-one-door) was not
  there and no film exists. When it lands, `wrong_file` in `thing.rs` should open every kind as it
  opens a show now, or hand over to `check-thing`.
- `check-shelf` should call `shelf_film::stale(&root.join("shelf"))` once that is merged.
- Links to the Shelf from the home page and from `docs/design/library.md`, and "Shelf" in
  `docs/terms.json`. A test holds the home page's menu to five places, so the link goes elsewhere on
  it or that test changes on purpose.
- A `check-shelf` step beside `check-site-docs` in `ci.yml` and `pages.yml`. Until then CI checks
  the Shelf through the test `the_shelf_of_this_repository_is_current`.
- Cards link to the file until shelf-every-thing-has-its-own-page makes pages to link to.
- Download counts from Releases, read when the page is made.

## Second reading

Read 2026-12-22 by an agent that did not write it, against the source at eb30f83. No cargo command was
run and no Rust was compiled. Verdict: **ready for the lane**, with the lead's yes on the digest (below).

Checked: every name, import, type, borrow and visibility in `xtask/src/shelf/` against its definition;
the two gate edits; `rustfmt --check --edition 2021 xtask/src/main.rs` (clean, it follows every module);
`scripts/todo.py check`; `check_site.py`; 25 Python tests; 68 node tests.

Fixed:

- `scripts/check_site.py`, `_check_sitemap`: any `sitemap.xml` below `site/` could list any page, so a
  page missing from the site's own sitemap would have passed. A folder's sitemap now counts only for
  its own folder. Its test: `test_a_folders_sitemap_cannot_stand_in_for_the_sites_own`. An overlong
  line of the docstring was wrapped.
- `xtask/src/shelf/thing.rs`, `wrong_words`: `words` was the only text that was not checked. A line
  break in one would have broken "a thing adds one line", and it had no limit. Now 40 letters on one
  line; said in `docs/developers/shelf.md` and added to `every_wrong_word_is_named_at_once`.
- `todo/shelf-a-page-of-things-to-get.md`: the rule for the `shelf` release.

What was asked, and the answers:

- **The gate.** `ci()` gains one call that can only add a failure. In `check_site.py` no other check
  changed and no old test was edited. What is different for every page: a folder's `index.html` is now
  expected at the folder's address (none but the Shelf's exists).
- **Cargo.lock.** `"toml 0.9.12+spec-1.1.0"` is right: two versions of toml are locked, so the
  version is written; lumap-app, lumap-core and lumap-session have the same words. It is in order.
  `cargo metadata --locked --format-version 1` settles it. shelf-films has byte for byte the same
  line and the same `toml.workspace = true`: merged, each is there once.
- **The digest** is a true duplicate of `update::offer::sha256_hex`. xtask depends on lumap-core only.
  lumap-session is no way out: it brings lumap-control, midir and ALSA into `cargo run -p xtask`, and
  CI's Website job runs that before it installs `libasound2-dev`. One digest in lumap-core is the clean
  end, and moves updater code, so it is for the lead. The copy is right: its constants equal the
  updater's, and the same steps written in Python agree with hashlib for every length from 0 to 199.
  Its test has the published values for the empty string, "abc" and a two-block input.
- **Safety.** All free text goes through `escape` or serde; kind, needs, licence and id reach the page
  only when they passed a fixed list or pattern. `thing.toml` has no links, so none can be
  `javascript:`. `shelf.js` uses `textContent` only. An id or a file name cannot hold `/`, `\` or `..`
  at its start. Not covered: a symbolic link inside a thing's folder is followed, and the file a person
  gets has no size limit. Both belong to `check-thing` before anybody else's things are taken.
- **The made files** are byte for byte what `page.rs` and `mod.rs` write from the same templates
  (compared with a script): LF, one newline at the end, and `* text=auto eol=lf` keeps them so on Windows.
- **site_docs.** Each of the six items made `pub` is used, and no other is needed.

Each test, without the change:

- The Rust tests cannot compile without the new module. Read against a broken version of it, each one
  fails when the thing it names is taken out; none has an assert that may be skipped.
  `the_shelf_of_this_repository_is_current` reads the committed files, so it fails on any stale one.
- `test_a_folder_may_keep_its_own_sitemap_when_robots_names_it` fails with the old checker (run), and
  the new Python test fails with the checker of eb30f83 (run).
- `shelf.test.mjs` cannot load without `site/shelf.js`. Its last test reads the text of `page.rs`, so it
  is a check of wording, not of the made page: point it at a made page once there is a card.

For the lead:

- `cargo xtask docs` has to be run and committed in the same landing, or `check-site-docs` fails.
- shelf-films shows `version = "1.0"`; here a version is a whole number and that is refused. The film
  tool reads `version = 1` too, so its guide and tests should use that. Its limits (1,500,000 and
  80,000 bytes) are a little under these, so its films pass; one pair of constants is better.
- `main.rs` will conflict with shelf-films in the module list and the usage line: keep both.
- The page is reached by its address and the sitemap only; nothing links to it yet. It says it is empty,
  but its description for search engines ("things people can add to lumap") does not.
- `.shelf-flashes` uses the live colour for "This one flashes"; CLAUDE.md keeps that colour for show
  mode, blackout and destructive choices.
- `docs/plans/untested/README.md` is not on this branch; it was read from the main checkout.
