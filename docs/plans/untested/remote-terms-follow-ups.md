# remote-terms-follow-ups: the phone keeps its word list, and the thumb bar's words are explained

The page tests ran. **No Rust line here was compiled or run.**

## Files changed

- `crates/lumap-control/assets/remote-terms.js`, `remote.html`, `remote.css`, `remote.js`
- `crates/lumap-control/src/web/assets.rs`: `/remote-terms.js` is served with one line before it,
  `globalThis.LUMAP_VERSION = '<version>';`, by which the phone keeps the list.
- `crates/lumap-app/src/editor/ui_tests/terms_tests.rs`: reads `lumap_core::terms::all()`.
- `docs/terms.json`: two new words, **Hold to Blackout** and **Launch**, so the phone's sentences
  come from the one list. `docs/ordinary-names.txt`: *Launch* out, *Words on this page* in.
- `tests/remote/terms.test.mjs`, `tests/remote/harness.mjs`
- `docs/interactive/phone-remote.md`, `CHANGELOG.md`

## Tests written (name, and the exact command that runs them)

`node --test tests/remote/*.test.mjs` (ran 2026-12-22: `# tests 239`, `# pass 239`, `# fail 0`):

- `the second visit opens a "?" with no fetch, and a new version of lumap fetches again`
- `with the computer away a kept list still opens, and with none the "?" says when to try again`
- `a long press on the name of the link says what the thumb bar does, and presses nothing`
- `the words close by Close, Esc and a tap outside, and focus goes back to what opened them`
- `the full link, which shows no name, gets the words from the "?" of the cues`

`cargo nextest run -p lumap-control --all-features -E 'test(/web::assets/)'` (not run):

- `the_phone_keeps_the_list_by_lumaps_version`;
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

- `concat!` with `include_str!` and `env!` inside it, which I believe compiles and did not try.
- The full link shows no name at the top (a test holds that), so it has the sheet only from the `?`
  of four cards.
- A tap on the name opens the sheet too, not only a long press: Enter, a switch and a screen reader
  all arrive as a tap, and the `?` after the name invites one.
- lumap's version can now be read by whoever can open the page, before pairing.
- Between two releases a build from source keeps the old sentences on a phone that has them, since
  the version is the same.

## Left on the to-do

Nothing but the checks above.
