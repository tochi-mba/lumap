# shelf-every-thing-has-its-own-page

Written 2026-12-22 by reading. No Rust was compiled or run. The page script, its tests and the site
checker were run (results below).

## Files changed

- New `xtask/src/shelf/thing_page.rs`: the page of one thing, and the page that stays when a thing
  was taken down.
- `xtask/src/shelf/page.rs`, `page.html`, new `list.html`: `page.html` is now the frame of every page
  of the Shelf; the list's own top moved to `list.html`. Places are filled in one pass (`fill`), so
  `{{main}}` typed by a maker stays text. A card links to the thing's page, not to its file.
- `xtask/src/shelf/thing.rs`: new keys `about`, `uses` (both have to be there), `without`, `does`,
  `settings`, `changed`, `still`; a folder with `removed` is a thing taken down; every text refuses
  control characters, not only a line break.
- `xtask/src/shelf/mod.rs`: writes the pages and lists them in `site/shelf/sitemap.xml`; `index.json`
  gains `page`, and has no `clip` for a thing with `still = true`.
- `site/shelf.js` (one line: a card without a film), `site/shelf.css`.
- `scripts/check_site.py`: two rules added, none loosened: a film's `src` and `poster` have to be
  there, and no film may have `autoplay`.
- `docs/developers/shelf.md`, `CHANGELOG.md`, the to-do's `files:` line and a note.

No new command: `cargo xtask shelf` and `check-shelf` make and check the new pages through the same
`build`, so `xtask/src/main.rs` is not touched.

**Generated files to expect.** `shelf/` does not exist, so `cargo xtask shelf` must write nothing:
`site/shelf/index.html`, `index.json` and `sitemap.xml` stay byte for byte as committed, and there is
no `site/shelf/<id>/`. A script that filled the new templates gave the committed `index.html` exactly.
`cargo xtask docs` has to be run for `docs/developers/shelf.md`: expect
`site/docs/developers/shelf.html` and what the docs command keeps beside it (`site/docs/search.json`,
the sitemap, the neighbours' next links). The page of a thing with `remix = true` links to that docs
page, so it has to exist before such a thing is listed.

## Tests written

Not run: `cargo nextest run -p xtask -E 'test(/shelf::/)'`

In `xtask/src/shelf/tests/thing_page.rs`:

- `a_page_has_everything_in_its_order`
- `a_part_with_nothing_to_say_is_left_out`
- `a_film_waits_for_a_press_and_a_warning_stands_before_it`
- `a_thing_that_does_not_move_has_a_still_and_no_player`
- `a_link_in_a_chat_shows_the_thing`
- `what_a_maker_typed_is_only_ever_text`
- `a_folder_that_is_no_plain_name_is_refused`
- `what_only_the_page_says_is_checked_too`
- `the_check_fails_on_a_things_page_that_is_old_or_gone`
- `the_sitemap_has_every_page`
- `more_like_this_is_the_same_kind_first_and_then_the_same_needs`
- `a_thing_that_was_taken_down_leaves_a_page_that_says_why`

Beside the code: `an_id_is_never_a_path` (`thing.rs`),
`what_is_put_in_a_page_is_not_filled_in_itself` (`page.rs`).

Changed in `tests.rs`, because what they pin changed: the two sample things have the new keys;
`a_card_says_..._links_to_its_page` (was `..._its_file`) expects the page's address and
"1 KB to download"; the index test also reads `page`; `a_thing_that_leaves_something_out_is_not_listed`
has `uses` and `about` too.

Also: `cargo clippy -p xtask --all-targets -- -D warnings`, `cargo xtask check-shelf`,
`cargo xtask check-docs`, `cargo xtask docs`.

Run while writing:

- `node --test` with the gate's coverage flags on `tests/site/*.test.mjs`: 70 pass, 0 fail, 100 % of
  lines, branches and functions. New: a card with no film; the film's markup in `thing_page.rs`.
- `python3 -m unittest discover -s tests/site -p "test_*.py"`: 26 tests, OK. New:
  `test_a_film_and_its_still_have_to_be_there_and_wait_for_a_press`.
- `python3 scripts/check_site.py`: "site checks passed", and the same on a copy of the site with one
  page put together by a script from the literals in `thing_page.rs`.
- `rustfmt --edition 2021 --check xtask/src/main.rs`: clean. `python3 scripts/todo.py check`: clean.

## To check by hand in the app

Nothing in the app. On the website, once a first thing exists: its page by keyboard, on a phone, at
200 % zoom, with a screen reader and with JavaScript off. The scripted page was looked at in
headless Chrome at 1366 by 650 (the button shows without scrolling) and 390 by 900. The film was not
played, and nobody has pasted a link into a chat.

## To check on the real rig

Nothing.

## Least sure of

- `still = true` was not in the to-do. The to-do wants the check to fail on a page without a film; the
  brief wants a still and no player for a thing with none. So a missing film still fails, unless the
  thing says that it does not move. `check-shelf-films` (`xtask/src/shelf_film.rs`, not mine) does not
  know this key and would say "has no clip.mp4".
- The page has no script but the site's own `app.js`: the browser's `<video controls>` plays the film.
  So "play on press" is proved by the markup, not by a node test that presses. Reduced motion needs
  nothing, since no film ever starts by itself.
- `version` is a whole number: the Shelf's to-do and form count versions, the file on the release is
  `<id>-<version>`, and the films' to-do only compares it. The text that is wrong is
  `crates/lumap-session/examples/shelf_film/film.rs` line 7 (`version = "1.0"`), with the samples in
  `crates/lumap-session/tests/shelf_film.rs` and the test in `xtask/src/shelf_film.rs`. None are files
  of this change, so they are not fixed. The film tool reads a whole number as it is, so nothing breaks.
- "lumap cannot add this kind of thing from a file yet" was judged from the to-dos and a search, not
  by trying each kind.
- `Checked` says only what `cargo xtask shelf` looks at. What a thing needs and uses and whether it
  flashes is what its maker says, and the page says that.
- A `thing.toml` has no key for a link, so a maker can give none, and the test looks at every address on
  the page. If one is added, it needs its own https rule.
- Nothing stops somebody deleting a folder instead of taking the thing down; only the guide says not to.
- Where the compiler may disagree: `Frame { .. }.page()` with borrowed temporaries as the last expression
  of `page`; `sitemap<'a>(ids: impl Iterator<Item = &'a str>)`; the glob import through two test modules;
  the closures over `&&Listed` in `more`. Clippy: `wrong_words` and the longest tests are near 100 lines.
- The words of serde's errors ("missing field") are matched, as the older tests do.

## Left on the to-do

- 'Add to lumap': no `lumap:` link is registered, so a button would do nothing (links-that-open-lumap,
  shelf-get-it-from-the-site-and-from-lumap).
- Pictures for the three steps, from the app's own screenshot test.
- The third step for every kind but a show, once lumap can add one. Until then such a thing has no way onto
  a wall, so do not list one.
- The 'Checked' line and `uses` from the output of `check-thing`, not from the maker
  (shelf-what-keeps-it-safe-and-honest).
- Removed things in `index.json`, for lumap to show under Mine.
- `.shelf-flashes` on the card still uses the live colour, which CLAUDE.md keeps for show mode, Blackout and
  destructive choices; the new page's warning uses the colour of text.

## Second reading

2026-12-22, by somebody who did not write it. Read only: no cargo command was run.

**Verdict: ready for the lane.**

Read as a compiler, nothing wrong found: `tests.rs` with `mod thing_page;` finds `tests/thing_page.rs`; the
glob import reaches the helpers and `shelf`'s own items; in `Frame { .. }.page()` no temporary borrows a
local with a destructor; the closures in `more` take `&&Listed` by coercion; `ids` is used up before
`things` is moved; no function is over 100 lines. `rustfmt --check` is clean.

Fixed:

- `docs/developers/shelf.md`: the sample said `needs_lumap = "0.17.0"`, which `check-shelf` refuses while
  lumap is 0.16.0. It says 0.16.0, and the table says it is never newer than this repository's. New test
  `the_guides_samples_are_accepted` puts both samples of the guide through the command.
- `xtask/src/shelf_film.rs`: `check-shelf-films` asked a film of a thing with `still = true`, and of one
  that was taken down. It no longer does; new test
  `a_thing_that_does_not_move_or_was_taken_down_needs_no_film`.
- `version = "1.0"` is now a whole number in `film.rs` line 7, `crates/lumap-session/tests/shelf_film.rs` and
  the test in `xtask/src/shelf_film.rs`. The Shelf takes only a whole number; the film tool takes both.
- `site/shelf.css`, `xtask/src/shelf/page.rs`: "This one flashes" on a card is the colour of text with the same
  icon as the page (`FLASH_ICON`, one copy). The line about this under "Left on the to-do" is done.

Where a maker's words land: text and double-quoted attributes go through `escape` (`&`, `<`, `>`, `"`);
`index.json` through serde_json; no address, script, style or sitemap entry has any. Ids, kinds, needs,
uses, licences, dates, versions, the checksum and the file's name are each held to a list or an alphabet.
An id has no dot, so it cannot be `..`, `index.html`, `index.json` or `sitemap.xml`.

Would each test fail without the change? By reading, yes for all in `tests/thing_page.rs`: they read pages,
keys or messages that did not exist. `what_a_maker_typed_is_only_ever_text` types into every free text of a
listed thing, and taking `escape` off any one of them breaks it (`<script`, `<b>` or `<a href='`); the two of
a removed thing are in `a_thing_that_was_taken_down_leaves_a_page_that_says_why`. In `test_check_site.py`
three cases fail without the rule for files and one without the rule for `autoplay`.

Run: `node --test` with the coverage flags (70 pass, 100 %), `pytest tests/site` (26 pass),
`check_site.py`, `todo.py check`, and a script that fills the frame, `list.html` and `empty.html`: the same
4011 characters as the committed `site/shelf/index.html`.

"lumap cannot add this kind of thing from a file yet": every file dialog of the app takes a show, a mapping,
a setlist, a picture or film, a sound, a track, a text or ffmpeg, and none takes a thing of another kind.
"Menu, then Open…" is what `shell.rs` shows.

Not decided here:

- `cargo xtask shelf-film --all` still writes a `clip.mp4` for a thing with `still = true` (`check-shelf` then
  names it) and fails on a thing that was taken down ("no version").
- A name may hold marks that turn the direction of writing (U+202E). It stays text, but can be shown backwards.
- A thing in the earlier form is refused by file and key, one missing key at a time, in serde's words
  ("missing field `about`").
- `check-shelf-films` allows 1,500,000 and 80,000 bytes, `check-shelf` 1536 and 80 times 1024.
