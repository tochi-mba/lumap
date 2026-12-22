# remote-terms-follow-ups: the phone keeps its word list, and the thumb bar's words are explained

The page tests ran. **No Rust line here was compiled or run.**

## Files changed

- `crates/lumap-control/assets/remote-terms.js`, `remote.html`, `remote.css`, `remote.js`
- `crates/lumap-control/src/web/assets.rs`: `/remote-terms.js` is served with one line before it,
  `globalThis.LUMAP_WORDS = '<number>';`, by which the phone keeps the list.
- `crates/lumap-app/src/editor/ui_tests/terms_tests.rs`: reads `lumap_core::terms::all()`.
- `docs/terms.json`: two new words, **Hold to Blackout** and **Launch**, so the phone's sentences
  come from the one list. `docs/ordinary-names.txt`: *Launch* out, *Words on this page* in.
- `tests/remote/terms.test.mjs`, `tests/remote/harness.mjs`
- `docs/interactive/phone-remote.md`, `CHANGELOG.md`

## Tests written (name, and the exact command that runs them)

`node --test tests/remote/*.test.mjs` (ran 2026-12-22: `# tests 239`, `# pass 239`, `# fail 0`):

- `the second visit opens a "?" with no fetch, and a lumap with another list fetches again`
- `with the computer away a kept list still opens, and with none the "?" says when to try again`
- `a long press on the name of the link says what the thumb bar does, and presses nothing`
- `the words close by Close, Esc and a tap outside, and focus goes back to what opened them`
- `the full link, which shows no name, gets the words from the "?" of the cues`

`cargo nextest run -p lumap-control --all-features -E 'test(/web::assets/)'` (not run):

- `the_phone_keeps_the_list_by_the_list_itself_and_no_stranger_reads_the_version`;
  `every_name_the_page_explains_is_in_the_one_list` also reads the thumb bar's words now.

`cargo nextest run -p lumap-app --all-features -E 'test(/terms_tests/)'` (not run, tests unchanged).

`cargo xtask docs` must run before the gate: `docs/reference/glossary.md`, `site/docs` and the
site's word files are made from `docs/terms.json` and are stale until then.

## To check by hand in the app

- On a real phone, iPhone and Android: hold the link's name. No menu or text selection of the
  phone's own comes up, and the sheet stays open when the finger lifts.
- The name of the link, now a button, still looks like the small tag it was, with a `?`.

## To check on the real rig

- Nothing: it only reads.

## Least sure of

- The full link shows no name at the top (a test holds that), so it has the sheet only from the `?`
  of four cards.
- A tap on the name opens the sheet too, not only a long press: Enter, a switch and a screen reader
  all arrive as a tap, and the `?` after the name invites one.

## Left on the to-do

Nothing but the checks above.

## Second reading 2026-12-22

Read, not built; the page tests ran on this tip (`# tests 242`, `# pass 242`, `# fail 0`).

- Fixed: `/remote-terms.js` is served to a phone that has not been let in, and it said lumap's
  version. It now opens with a number made from the word list itself (`terms_js` in `assets.rs`),
  which tells no more than `/remote-terms.json`, served beside it as before. A build from source with
  new sentences is noticed too. Two tests hold it, one in Rust and one on the page's files.
- Fixed: a link from a kept list is made only for an `https://` address. All other text already
  went through `textContent`. The phone keeps one entry, about 120 KB, replaced and never added
  to. It can be written by whatever is served from the same address and port: lumap, or over
  plain http somebody who can change the traffic.
- Fixed: the inner closure of `nw_terms` in `terms_tests.rs` is `move`, so it borrows no local.
- Not decided: the page's files and the word list are given to a stranger, as before this change, and
  by comparing them with the public source somebody can still tell about which release this is.

For the lane: `cargo nextest run -p lumap-control --all-features -E 'test(/web::assets/) or
test(/web::sync_tests/) or test(page_never_builds_markup_from_names)'`, then `terms_tests` in
lumap-app. Most likely to fail to compile: the constant captured in `format!` in `terms_js`,
the closures of `nw_terms`, the `Hasher` import.
