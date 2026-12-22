---
id: newcomer-reaches-first-light
title: Docs: the newcomer's first link, the README and the site all lead to Light up my wall
status: open
priority: 1
area: docs
files: [crates/lumap-app/src/editor/help_topics.rs, crates/lumap-app/src/editor/panels/start.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-session/src/state/live_checks.rs, README.md, site/index.html, docs/get-started/first-light.md, docs/get-started/window.md, docs/reference/troubleshooting.md, docs/terms.json]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (docs against the app: every bold, italic and backticked phrase on the 105 guide pages and the README looked up in crates/), not run. Blocker for a new person: the welcome button 'New here? Follow the first show' opens window.md (crates/lumap-app/src/editor/help_topics.rs 13-14); README and site/index.html never mention Light up my wall, though docs/get-started/first-light.md is good and every label on it matches. window.md 131 says F1 or ? jumps to the matching guide page; it only toggles the shortcuts list (shortcuts.rs 342). Card help covers 9 old cards and none of this round's features; terms.json has no entry for Party now, song strip, Fit all to scan, Try your hands and four more. Only go-live lines link to troubleshooting; status-bar, scan and recorder errors do not, and the page has no entry for party, notifications, quiet hours, first light or the companion, and its go-live table misses two lines the app shows (live_checks.rs 43, 185). See site-says-how-to-get-past-smartscreen. Done: the welcome link opens first-light.md; README and site lead with it; F1 opens the page for the card under the pointer or the doc says what it does; terms and card help cover this round; every error has a 'Why?' link that lands on a troubleshooting entry (an xtask check).

## Added 2026-12-22 (todo review: where it lives, what is already under way, UI/UX, done; read from the code, not run)

Check first. On 2026-12-22 the working tree of the branch `claude/lumap-todos-1f7576` held
uncommitted edits that do part of this: `FIRST_SHOW_TARGET` in
`crates/lumap-app/src/editor/help_topics.rs` pointed at `get-started/first-light.md`, and
`README.md` and `site/index.html` named "Light up my wall". If those landed, the first two
lines of "Done" are finished; read the files before doing them again, and note that a
session may be holding this to-do without a claim.

Where it lives (now in the front matter). The welcome button "New here? Follow the first
show" is in `crates/lumap-app/src/editor/panels/start.rs`; its target in
`crates/lumap-app/src/editor/help_topics.rs`; "Light up my wall" is `START` in
`crates/lumap-app/src/editor/panels/first_light/words.rs`; F1 and ? are in
`crates/lumap-app/src/editor/shortcuts.rs`; the go-live lines in
`crates/lumap-session/src/state/live_checks.rs`; the pages `docs/get-started/first-light.md`,
`docs/get-started/window.md` and `docs/reference/troubleshooting.md`; the words in
`docs/terms.json`.

UI/UX.
- The first thing a new person reads, wherever they come from (the welcome screen, the
  README, the site), names the same button with the same words: "Light up my wall".
- F1 (and ?): decide one behaviour and make the page and the app agree. Opening the guide
  page for the card under the pointer is the helpful one; if it stays a list of shortcuts,
  `window.md` must say that.
- "Why?" beside an error: every error a person can see (status bar, scan, recorder, go-live)
  ends with a link "Why?" that opens the troubleshooting entry for it, in the app's own help
  sheet, not a browser, so it works offline. During a show help links are disabled already
  (the "LIVE LOCK" explanation in `help_topics.rs`); keep that, and never open help on the
  projector.
- The link has a spoken name that says where it goes ("Why? Opens: No sound"), and is
  reached with Tab.
- Card help and `docs/terms.json` gain this round's features (Party now, song strip, Fit all
  to scan, Try your hands and the rest the audit names).
- Words to update: the pages above, `README.md`, `site/index.html`, then `cargo xtask docs`;
  `CHANGELOG.md`.

Done looks like: a UI test clicks "New here? Follow the first show" and the help sheet shows
the first-light page; a test for what F1 does; an xtask check (beside
`cargo xtask check-docs`) that fails when an on-screen error has no troubleshooting entry;
`cargo xtask check-site-docs` green; the troubleshooting page has entries for party,
notifications, quiet hours, first light and the companion, and its go-live table has every
line `live_checks.rs` can show.

Split when taken.
1. The welcome link, the README and the site lead to "Light up my wall".
2. F1.
3. Terms and card help for this round.
4. "Why?" on every error, the missing troubleshooting entries and the xtask check.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
